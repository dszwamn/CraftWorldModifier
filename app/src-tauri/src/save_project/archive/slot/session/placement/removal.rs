//! Remove selected placements into a new, self-contained export. The original
//! slot, the source export and its working session are never write targets.
use super::*;
use ctw_structure::save_objects::placement::remove_added_copy;
use std::sync::{Mutex, OnceLock};

pub(super) const MANIFEST: &str = "removal.json";
const FORMAT: &str = "ctw-object-removal/1";
const BAD_RESULT: &str = "移除副本与核对记录不一致，请重新选择副本";
const NOT_OPEN: &str = "请先在工具里打开并核对新增对象副本";

fn opened() -> &'static Mutex<std::collections::BTreeMap<PathBuf, String>> {
    static OPEN: OnceLock<Mutex<std::collections::BTreeMap<PathBuf, String>>> = OnceLock::new();
    OPEN.get_or_init(|| Mutex::new(Default::default()))
}
// Only paths returned by a successful export or selected by the native picker
// are eligible. Browser input cannot introduce another folder or output root.
pub(super) fn remember(path: &Path, revision: &str) -> Result<()> {
    opened()
        .lock()
        .map_err(|_| NOT_OPEN)?
        .insert(path.to_owned(), revision.to_owned());
    Ok(())
}

fn names(file: &str) -> Result<[PathBuf; 3]> {
    let [original, applied] = files(file)?;
    Ok([original, Path::new("added").join(file), applied])
}

struct Output {
    bytes: Vec<u8>,
    doc: Value,
    files: [PathBuf; 3],
}

impl Output {
    fn build(raw: &[u8], added: &Candidate, serials: &[u32]) -> Result<Self> {
        let p = &added.project;
        let file = p["file"].as_str().ok_or(INVALID)?;
        let paths = names(file)?;
        let slot = crate::save_tables::inventory_start(&crate::save_table(raw, false)?)?;
        let (bytes, proof) = remove_added_copy(raw, &added.bytes, slot, serials)?;
        crate::save_tables::check(&bytes, Some(file))?;
        let stock = unchanged(raw, &bytes, false)?;
        let technologies = unchanged(raw, &bytes, true)?;
        let original_restored = bytes == raw;
        let count = p["proof"]["rows"].as_array().ok_or(INVALID)?.len();
        if original_restored != (serials.len() == count)
            || p["stock"] != stock
            || p["technologies"] != technologies
            || p["result_sha256"] != proof.restored_sha256
            || p["proof"]["residents"] != proof.residents
            || p["proof"]["rooms"] != proof.rooms
            || p["proof"]["quests"] != proof.quests
            || p["proof"]["creatures"] != proof.creatures
        {
            return Err(BAD_RESULT.into());
        }
        let doc = json!({"format":FORMAT,"file":file,"parent":p,"parent_revision":added.revision,
            "removed":serials,"retained":proof.retained,"stock":stock,"technologies":technologies,
            "result_sha256":digest(&bytes),"result_bytes":bytes.len(),"original_restored":original_restored,
            "loaded_in_game":false});
        if encode(&doc)?.len() > LIMIT {
            return Err("移除副本清单过大".into());
        }
        Ok(Self {
            bytes,
            doc,
            files: paths,
        })
    }

    fn reply(&self, dir: &Path) -> Result<Value> {
        Ok(
            json!({"ok":true,"read_only":true,"isolated":true,"loaded_in_game":false,
            "path":dir,"original_path":dir.join(&self.files[0]),"added_path":dir.join(&self.files[1]),
            "save_path":dir.join(&self.files[2]),"project_path":dir.join(MANIFEST),
            "revision":digest(&encode(&self.doc)?),"project":self.doc}),
        )
    }

    fn check(&self, dir: &Path, raw: &[u8], added: &Candidate) -> Result<()> {
        check_tree(dir, MANIFEST, &self.files)?;
        if read_limited(dir, Path::new(MANIFEST), LIMIT)? != encode(&self.doc)?
            || read_limited(dir, &self.files[0], MAX_FILE)? != raw
            || read_limited(dir, &self.files[1], MAX_FILE)? != added.bytes
            || read_limited(dir, &self.files[2], MAX_FILE)? != self.bytes
        {
            return Err(BAD_RESULT.into());
        }
        Ok(())
    }
}
fn validate_selection(serials: &[u32]) -> Result<()> {
    if serials.is_empty()
        || serials.len() > 512
        || serials[0] == 0
        || serials.windows(2).any(|x| x[0] >= x[1])
    {
        return Err("需按编号顺序选择一至 512 个不同的新增对象".into());
    }
    Ok(())
}

pub(super) fn reopen_result(dir: &Path) -> Result<Value> {
    plain(dir, true)?;
    let manifest = read_limited(dir, Path::new(MANIFEST), LIMIT)?;
    let doc: Value = serde_json::from_slice(&manifest).map_err(|_| BAD_RESULT)?;
    if doc["format"] != FORMAT
        || doc["parent"]["format"] != KIND
        || doc["file"] != doc["parent"]["file"]
        || doc["removed"].as_array().is_none_or(|a| a.len() > 512)
    {
        return Err(BAD_RESULT.into());
    }
    let serials: Vec<u32> =
        serde_json::from_value(doc["removed"].clone()).map_err(|_| BAD_RESULT)?;
    validate_selection(&serials)?;
    let files = names(doc["file"].as_str().ok_or(BAD_RESULT)?)?;
    check_tree(dir, MANIFEST, &files)?;
    let raw = read_limited(dir, &files[0], MAX_FILE)?;
    let added = rebuild(&raw, &doc["parent"])?;
    if added.revision != doc["parent_revision"]
        || read_limited(dir, &files[1], MAX_FILE)? != added.bytes
    {
        return Err(BAD_RESULT.into());
    }
    let output = Output::build(&raw, &added, &serials)?;
    if output.doc != doc || encode(&doc)? != manifest {
        return Err(BAD_RESULT.into());
    }
    output.check(dir, &raw, &added)?;
    output.reply(dir)
}

pub(super) fn export(
    path: &Path,
    revision: &str,
    serials: &[u32],
    out: &Path,
    excluded: &[PathBuf],
) -> Result<Value> {
    validate_selection(serials)?;
    if !hash(revision)
        || opened()
            .lock()
            .map_err(|_| NOT_OPEN)?
            .get(path)
            .map(String::as_str)
            != Some(revision)
    {
        return Err(NOT_OPEN.into());
    }
    let (raw, added) = verified_pair(path)?;
    if added.revision != revision {
        return Err("新增副本版本已变化，请重新核对".into());
    }
    let output = Output::build(&raw, &added, serials)?;
    let mut roots = excluded.to_vec();
    roots.push(path.to_owned());
    let tmp = copy_output::stage(&roots, out, ".remove-")?;
    let dir = tmp.path();
    for (relative, bytes) in output.files.iter().zip([&raw, &added.bytes, &output.bytes]) {
        let file = dir.join(relative);
        fs::create_dir(file.parent().ok_or(INVALID)?).map_err(io)?;
        verified_file(&file, bytes)?;
    }
    verified_file(&dir.join(MANIFEST), &encode(&output.doc)?)?;
    output.check(dir, &raw, &added)?;
    // The selected parent may have been replaced while the new file was staged.
    let files = files(added.project["file"].as_str().ok_or(INVALID)?)?;
    plain(path, true)?;
    check_tree(path, DOC, &files)?;
    if read_limited(path, Path::new(DOC), LIMIT)? != encode(&added.project)?
        || read_limited(path, &files[0], MAX_FILE)? != raw
        || read_limited(path, &files[1], MAX_FILE)? != added.bytes
    {
        return Err("另存期间原件或新增副本发生变化，未发布".into());
    }
    let folder = copy_output::finish(tmp, out, "removed")?;
    output.reply(&folder)
}

#[tauri::command(async)]
pub(crate) fn remove_placed_objects(
    path: PathBuf,
    revision: String,
    serials: Vec<u32>,
) -> Result<Value> {
    static BUSY: Mutex<()> = Mutex::new(());
    let _task = BUSY
        .try_lock()
        .map_err(|_| "正在另存移除结果，请勿重复提交")?;
    let mut roots = excluded();
    roots.extend(crate::save_roots());
    roots.extend(crate::local_data::runtime_root());
    roots.push(crate::reports::output_dir(ROOT)?);
    export(
        &path,
        &revision,
        &serials,
        &crate::reports::output_dir(DIR)?,
        &roots,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selections_require_a_known_export_and_ordered_new_ids() {
        for serials in [vec![], vec![0], vec![4, 4], vec![4, 2], (1..=513).collect()] {
            assert!(validate_selection(&serials).is_err());
        }
        assert!(validate_selection(&[4, 8]).is_ok());
        let unknown = Path::new("not-a-selected-export");
        assert_eq!(
            export(unknown, &"f".repeat(64), &[6], unknown, &[]).unwrap_err(),
            NOT_OPEN
        );
        assert!(names("../game1.sav").is_err());
    }
}
