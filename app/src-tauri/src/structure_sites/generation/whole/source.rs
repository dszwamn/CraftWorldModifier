//! Room resolution for the *active* script. ModSystem prepends the current
//! mod to Levels. Never switch that global or replace a mod-owned namesake.
//! Preview only inspects paths. Only a confirmed load may create a temporary
//! copy of the verified room. Preserve its Python basename without clobbering.
use super::{LiveProcess, Result, CHANGED};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const INVALID: &str = "当前脚本的房间目录无法核对，请使用按层放置";
const COPY: &str = "当前脚本目录不能暂存房间文件，请改用按层放置";
const CLEANUP: &str = "临时房间文件未能自动清理，请检查模组的 levels 目录";
const MAX: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Source {
    original: PathBuf,
    folder: Option<PathBuf>,
}

fn component(s: &str) -> bool {
    let first = s.split('.').next().unwrap_or_default().to_ascii_uppercase();
    !s.is_empty()
        && s.len() <= 64
        && !s.starts_with('.')
        && !s.ends_with('.')
        && !s.contains("..")
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
        && !matches!(first.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        && !(first.len() == 4
            && (first.starts_with("COM") || first.starts_with("LPT"))
            && first.as_bytes()[3].is_ascii_digit())
}

fn plain(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    !meta.file_type().is_symlink()
}

fn directory(dir: &Path, optional: bool) -> Result<bool> {
    match fs::symlink_metadata(dir) {
        Ok(m) if plain(&m) && m.is_dir() => Ok(true),
        Err(e) if optional && e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        _ => Err(INVALID.into()),
    }
}

fn room(path: &Path, digest: &str) -> Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path).map_err(|_| "找不到当前房间文件")?;
    if !plain(&meta) || !meta.is_file() || meta.len() > MAX as u64 {
        return Err(INVALID.into());
    }
    let bytes = fs::read(path).map_err(|_| "无法复读房间文件")?;
    if bytes.is_empty() || bytes.len() > MAX || crate::save_snapshots::digest(&bytes) != digest {
        return Err("房间模板已替换，请重新读取".into());
    }
    Ok(bytes)
}

fn script_id(words: [u32; 6], read: impl FnOnce(u32, usize) -> Result<Vec<u8>>) -> Result<String> {
    let n = words[4] as usize;
    let cap = words[5] as usize;
    if n > 64 || cap < n || cap < 15 || cap > 0x100000 {
        return Err(INVALID.into());
    }
    let bytes = if cap == 15 {
        words[..4]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>()
    } else {
        read(words[0], n + 1)?
    };
    if bytes.get(n) != Some(&0) {
        return Err(INVALID.into());
    }
    let id = std::str::from_utf8(&bytes[..n]).map_err(|_| INVALID)?;
    if !id.is_empty() && !component(id) {
        return Err(INVALID.into());
    }
    Ok(id.to_owned())
}

// Some worlds execute short callbacks in the default script context.
// Never combine the string header from one callback with the next one's
// characters. A stable change of context still invalidates the preview.
fn consistent(mut read: impl FnMut() -> Result<([u32; 6], String)>) -> Result<([u32; 6], String)> {
    let mut previous = None;
    for _ in 0..6 {
        let current = read().ok();
        if let Some(v) = current.as_ref() {
            if previous.as_ref() == Some(v) {
                return Ok(current.unwrap());
            }
            if v.0[5] > 15 && (v.1.is_empty() || v.1 == "default") {
                // Long string storage still owned by a mod. Allow a
                // transient callback to finish before accepting the root.
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        } else {
            std::thread::yield_now();
        }
        previous = current;
    }
    Err("当前脚本正在切换目录，请重新选择结构".into())
}
pub(super) fn script(p: &LiveProcess, slot: u32) -> Result<([u32; 6], String)> {
    consistent(|| {
        let bytes = p.read_bytes(slot, 24).map_err(|_| INVALID)?;
        if bytes.len() != 24 {
            return Err(INVALID.into());
        }
        let mut words = [0u32; 6];
        for (dst, part) in words.iter_mut().zip(bytes.chunks_exact(4)) {
            *dst = u32::from_le_bytes(part.try_into().map_err(|_| INVALID)?);
        }
        let id = script_id(words, |a, n| {
            p.read_bytes(a, n).map_err(|_| INVALID.to_string())
        })?;
        Ok((words, id))
    })
}
impl Source {
    pub(super) fn inspect(p: &LiveProcess, id: &str, file: &str, digest: &str) -> Result<Self> {
        let image = PathBuf::from(p.image_path().ok_or(CHANGED)?);
        Self::resolve(image.parent().ok_or(CHANGED)?, id, file, digest)
    }
    fn resolve(root: &Path, id: &str, file: &str, digest: &str) -> Result<Self> {
        let levels = root.join("Levels");
        directory(&levels, false)?;
        if !file.strip_suffix(".map").is_some_and(component) {
            return Err(INVALID.into());
        }
        let original = levels.join(file);
        room(&original, digest)?;
        let folder = if id.is_empty() || id == "default" {
            None
        } else {
            if !component(id) {
                return Err(INVALID.into());
            }
            let mods = root.join("mods");
            directory(&mods, false)?;
            let active = mods.join(id);
            directory(&active, false)?;
            let folder = active.join("levels");
            if directory(&folder, true)? {
                let path = folder.join(file);
                if path.try_exists().map_err(|_| INVALID)? {
                    room(&path, digest)
                        .map_err(|_| "本局模组有不同的同名房间，保持原文件，请按层生成")?;
                }
            }
            Some(folder)
        };
        Ok(Self { original, folder })
    }
    pub(super) fn key(&self) -> String {
        let path = self.folder.as_ref().unwrap_or(&self.original);
        crate::save_snapshots::digest(path.as_os_str().as_encoded_bytes())
    }
    pub(super) fn scoped(&self) -> bool {
        self.folder.is_some()
    }
    pub(super) fn stage(&self, digest: &str) -> Result<Staged> {
        let mut stage = Staged {
            file: None,
            created: None,
            owned: None,
        };
        let Some(dir) = &self.folder else {
            return Ok(stage);
        };
        let bytes = room(&self.original, digest)?;
        let parent = dir.parent().ok_or(INVALID)?;
        directory(parent.parent().ok_or(INVALID)?, false)?;
        directory(parent, false)?;
        if !directory(dir, true)? {
            fs::create_dir(dir).map_err(|_| COPY)?;
            stage.created = Some(dir.clone());
        }
        directory(dir, false)?;
        let destination = dir.join(self.original.file_name().ok_or(INVALID)?);
        // Publish the complete file atomically. If an identically named
        // asset already exists it must match exactly and can never be ours.
        if !destination.try_exists().map_err(|_| COPY)? {
            let mut tmp = tempfile::Builder::new()
                .prefix("ctwr_")
                .suffix(".tmp")
                .tempfile_in(dir)
                .map_err(|_| COPY)?;
            tmp.write_all(&bytes)
                .and_then(|_| tmp.flush())
                .map_err(|_| COPY)?;
            tmp.into_temp_path()
                .persist_noclobber(&destination)
                .map_err(|_| COPY)?;
            stage.owned = Some(digest.to_owned());
        }
        stage.file = Some(destination);
        stage.check(self, digest)?;
        Ok(stage)
    }
}

pub(super) struct Staged {
    file: Option<PathBuf>,
    owned: Option<String>,
    created: Option<PathBuf>,
}
impl Staged {
    pub(super) fn check(&self, src: &Source, digest: &str) -> Result<()> {
        match (&self.file, &src.folder) {
            (None, None) => Ok(()),
            (Some(file), Some(dir)) if file.parent() == Some(dir.as_path()) => {
                directory(dir, false)?;
                if file.file_name() != src.original.file_name() {
                    return Err(CHANGED.into());
                }
                room(file, digest).map(|_| ())
            }
            _ => Err(CHANGED.into()),
        }
    }
    pub(super) fn finish(&mut self) -> Result<()> {
        if let (Some(file), Some(digest)) = (self.file.take(), self.owned.take()) {
            let parent = file.parent().ok_or(CLEANUP)?;
            let active = parent.parent().ok_or(CLEANUP)?;
            for dir in [active.parent().ok_or(CLEANUP)?, active, parent] {
                directory(dir, false).map_err(|_| CLEANUP)?;
            }
            // A third party may have replaced the temporary asset since
            // the game last saw it. Never remove that replacement.
            if file.try_exists().map_err(|_| CLEANUP)? {
                if room(&file, &digest).is_err() {
                    return Err("临时文件已被其他程序更改，保留该文件".into());
                }
                fs::remove_file(&file).map_err(|_| format!("{}（{}）", CLEANUP, file.display()))?;
            }
        }
        if let Some(dir) = self.created.take() {
            // Only this newly created, still empty directory. If the user put
            // anything in it meanwhile, leave the directory in place.
            match fs::remove_dir(dir) {
                Ok(()) => (),
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::DirectoryNotEmpty | std::io::ErrorKind::NotFound
                    ) =>
                {
                    ()
                }
                Err(_) => return Err(CLEANUP.into()),
            }
        }
        Ok(())
    }
}
impl Drop for Staged {
    fn drop(&mut self) {
        let _ = self.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MAP: &[u8] = b"test original room";
    fn fixture() -> (tempfile::TempDir, PathBuf, String) {
        let temp = tempfile::tempdir().unwrap();
        let active = temp.path().join("mods/example");
        fs::create_dir_all(&active).unwrap();
        fs::create_dir(temp.path().join("Levels")).unwrap();
        fs::write(temp.path().join("Levels/x.map"), MAP).unwrap();
        (temp, active, crate::save_snapshots::digest(MAP))
    }
    #[test]
    fn transient_script_never_mixes_headers_and_names() {
        let a = Ok(([1; 6], "mod_a".to_string()));
        let b = Ok(([1; 6], "mod_b".to_string()));
        let samples = [
            a.clone(),
            b.clone(),
            Err(INVALID.to_string()),
            b.clone(),
            b.clone(),
        ];
        let mut iter = samples.into_iter();
        assert_eq!(consistent(|| iter.next().unwrap()), b);
        let mut alternate = [a, b].into_iter().cycle();
        assert!(consistent(|| alternate.next().unwrap()).is_err());
        assert!(consistent(|| Err(INVALID.into())).is_err());
    }
    #[test]
    fn only_valid_current_names() {
        for id in ["example", "mod_1-2.test", "10001", "_ok"] {
            assert!(component(id));
        }
        for id in [
            ".",
            "..",
            "x/levels",
            "x\\levels",
            "a:b",
            "NUL",
            "con.map",
            "com1",
            "lpt1.test",
            "C:",
            "x.",
            "x..x",
            "nul ",
            "",
        ] {
            assert!(!component(id), "{id}");
        }
        let mut hdr = [0; 6];
        hdr[5] = 15;
        assert_eq!(script_id(hdr, |_, _| panic!()).unwrap(), "");
        hdr[..2].copy_from_slice(&[u32::from_le_bytes(*b"defa"), u32::from_le_bytes(*b"ult\0")]);
        hdr[4] = 7;
        assert_eq!(script_id(hdr, |_, _| panic!()).unwrap(), "default");
        hdr[4] = 17;
        hdr[5] = 31;
        assert_eq!(
            script_id(hdr, |_, len| {
                assert_eq!(len, 18);
                Ok(b"example_current_1\0".to_vec())
            })
            .unwrap(),
            "example_current_1"
        );
        assert!(script_id(hdr, |_, _| Ok(vec![])).is_err());
        hdr[4] = 1024;
        assert!(script_id(hdr, |_, _| panic!()).is_err());
    }
    #[test]
    fn no_write_during_preview_and_no_copy_for_default() {
        let (tmp, active, digest) = fixture();
        for id in ["", "default"] {
            let src = Source::resolve(tmp.path(), id, "x.map", &digest).unwrap();
            assert!(!src.scoped());
            let stage = src.stage(&digest).unwrap();
            assert!(stage.owned.is_none());
            assert!(stage.file.is_none());
        }
        let modded = Source::resolve(tmp.path(), "example", "x.map", &digest).unwrap();
        assert!(modded.scoped());
        assert!(!active.join("levels").exists());
        assert!(Source::resolve(tmp.path(), "missing", "x.map", &digest).is_err());
        assert!(Source::resolve(tmp.path(), "example", "../x.map", &digest).is_err());
        fs::write(tmp.path().join("Levels/x.map"), "changed").unwrap();
        assert!(modded.stage(&digest).is_err());
        assert!(!active.join("levels").exists());
    }
    #[test]
    fn staging_is_private_and_unwinds_on_error() {
        let (tmp, active, digest) = fixture();
        let src = Source::resolve(tmp.path(), "example", "x.map", &digest).unwrap();
        let dir = active.join("levels");
        {
            let stage = src.stage(&digest).unwrap();
            assert_eq!(stage.file.as_deref(), Some(dir.join("x.map").as_path()));
            assert_eq!(fs::read(dir.join("x.map")).unwrap(), MAP);
            let plain = Source::resolve(tmp.path(), "default", "x.map", &digest).unwrap();
            assert!(stage.check(&plain, &digest).is_err());
        }
        assert!(!dir.exists());
        fs::create_dir(&dir).unwrap();
        let original = dir.join("x.map");
        fs::write(&original, b"custom").unwrap();
        assert!(Source::resolve(tmp.path(), "example", "x.map", &digest).is_err());
        assert!(src.stage(&digest).is_err());
        assert_eq!(fs::read(&original).unwrap(), b"custom");
        fs::write(&original, MAP).unwrap();
        let mut borrowed = src.stage(&digest).unwrap();
        assert!(borrowed.owned.is_none());
        borrowed.finish().unwrap();
        assert_eq!(fs::read(&original).unwrap(), MAP);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }
    #[test]
    fn modified_scratch_asset_is_never_removed() {
        let (tmp, active, digest) = fixture();
        let src = Source::resolve(tmp.path(), "example", "x.map", &digest).unwrap();
        let mut stage = src.stage(&digest).unwrap();
        let replaced = active.join("levels/x.map");
        fs::write(&replaced, b"changed").unwrap();
        assert!(stage.check(&src, &digest).is_err());
        assert!(stage.finish().is_err());
        drop(stage);
        assert_eq!(fs::read(&replaced).unwrap(), b"changed");
    }
    #[test]
    fn cleanup_leaves_other_files_alone() {
        let (tmp, active, digest) = fixture();
        let src = Source::resolve(tmp.path(), "example", "x.map", &digest).unwrap();
        let mut stage = src.stage(&digest).unwrap();
        let other = active.join("levels/another.map");
        fs::write(&other, b"other").unwrap();
        stage.finish().unwrap();
        assert_eq!(fs::read(&other).unwrap(), b"other");
        assert_eq!(fs::read_dir(other.parent().unwrap()).unwrap().count(), 1);
    }
}
