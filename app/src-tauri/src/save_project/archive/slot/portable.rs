//! Portable results store both complete slot trees, the original native
//! plan and (for a two-source room) its earlier world. No absolute source
//! path, undo token or duplicate copy of either slot's map is embedded.
use super::*;

const LIMIT: usize = 1024 * 1024;

pub(super) struct Read {
    pub(super) files: Files,
    applied: Vec<u8>,
    document: Vec<u8>,
    earlier: Option<Vec<u8>>,
}

fn hash(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

impl Record {
    pub(super) fn validate(&self) -> Result<()> {
        let bad = "槽位清单不完整、含重复文件或摘要错误";
        if self.format != FORMAT
            || !self.rehearsal_only
            || self.loaded_in_game
            || !valid_slot(&self.slot)
            || !hash(&self.revision)
            || self.sha256 != self.checksum()?
            || self.files.len() > MAX_COUNT
            || self.document.size > MAX_PLAN
            || self.document.size == 0
            || !hash(&self.document.sha256)
            || !(self.document.name == super::super::MANIFEST
                || self.document.name == added::MANIFEST
                || Standalone::ALL
                    .iter()
                    .any(|k| k.manifest() == self.document.name))
            || (self.document.name == added::MANIFEST) != self.earlier.is_some()
            || self.earlier.as_ref().is_some_and(|v| {
                v.name != self.applied.name || !(8..=MAX_FILE).contains(&v.size) || !hash(&v.sha256)
            })
            || !is_save_file(&self.applied.name)
            || !self.applied.name.to_ascii_lowercase().ends_with(".sav")
            || !(8..=MAX_FILE).contains(&self.applied.size)
            || !hash(&self.applied.sha256)
        {
            return Err(bad.into());
        }
        let mut seen = BTreeSet::new();
        let mut total = self.applied.size;
        let mut changed = false;
        for item in &self.files {
            if !is_save_file(&item.name)
                || item.size > MAX_FILE
                || !hash(&item.sha256)
                || !seen.insert(item.name.to_ascii_lowercase())
            {
                return Err(bad.into());
            }
            total += item.size;
            if item.name == self.applied.name {
                changed = item.sha256 != self.applied.sha256;
            } else {
                total += item.size;
            }
            if total > MAX_PAIR {
                return Err("整槽副本合计超过 256 MB".into());
            }
        }
        if !changed || !seen.contains("info") || !seen.contains("game1.sav") {
            return Err(bad.into());
        }
        Ok(())
    }
    fn paths(&self) -> Vec<PathBuf> {
        let mut paths = vec![Path::new(PLAN).join(&self.document.name)];
        if let Some(earlier) = &self.earlier {
            paths.push(Path::new(PLAN).join(added::EARLIER).join(&earlier.name));
        }
        for side in [BASE, APPLIED] {
            for item in &self.files {
                paths.push(Path::new(side).join(&self.slot).join(&item.name));
            }
        }
        paths
    }
    pub(super) fn read(&self, folder: &Path) -> Result<Read> {
        self.validate()?;
        let paths = self.paths();
        copy_output::check_tree(folder, MANIFEST, &paths)?;
        let manifest = || -> Result<()> {
            let raw = copy_output::read_limited(folder, Path::new(MANIFEST), LIMIT)?;
            let actual: Record = serde_json::from_slice(&raw).map_err(|_| STALE)?;
            if actual != *self {
                return Err(STALE.into());
            }
            Ok(())
        };
        manifest()?;
        let read = |sub: &Path, e: &Entry| -> Result<Vec<u8>> {
            let bytes = copy_output::read_limited(folder, &sub.join(&e.name), e.size)?;
            if bytes.len() != e.size || digest(&bytes) != e.sha256 {
                return Err(format!("{} 中的 {} 与整槽清单不符", sub.display(), e.name));
            }
            Ok(bytes)
        };
        let document = read(Path::new(PLAN), &self.document)?;
        let earlier = self
            .earlier
            .as_ref()
            .map(|item| read(&Path::new(PLAN).join(added::EARLIER), item))
            .transpose()?;
        let mut files = Files::new();
        let mut applied = Vec::new();
        let original_dir = Path::new(BASE).join(&self.slot);
        let applied_dir = Path::new(APPLIED).join(&self.slot);
        for item in &self.files {
            let raw = read(&original_dir, item)?;
            if item.name == self.applied.name {
                applied = read(&applied_dir, &self.applied)?;
                if raw.get(..8) != applied.get(..8) {
                    return Err(STALE.into());
                }
            } else if read(&applied_dir, item)? != raw {
                return Err(STALE.into());
            }
            files.insert(item.name.clone(), raw);
        }
        complete(&files, &self.applied.name)?;
        copy_output::check_tree(folder, MANIFEST, &paths)?;
        manifest()?;
        Ok(Read {
            files,
            applied,
            document,
            earlier,
        })
    }
    pub(in crate::save_project::archive) fn recheck(&self, folder: &Path) -> Result<()> {
        self.read(folder).map(|_| ())
    }
    pub(super) fn seal(&self, folder: &Path, archive: &Archive) -> Result<()> {
        let plan = folder.join(PLAN);
        fs::create_dir(&plan).map_err(|e| e.to_string())?;
        let body = match &archive.provenance {
            Provenance::Project => {
                serde_json::to_vec(&archive.review.project).map_err(|e| e.to_string())?
            }
            Provenance::Standalone(_, bytes) => bytes.clone(),
            Provenance::Added(a) => {
                let earlier = plan.join(added::EARLIER);
                fs::create_dir(&earlier).map_err(|e| e.to_string())?;
                copy_output::verified_file(&earlier.join(&self.applied.name), &a.earlier)?;
                a.manifest.clone()
            }
        };
        copy_output::verified_file(&plan.join(&self.document.name), &body)?;
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() > LIMIT {
            return Err("整槽清单超过 1 MB".into());
        }
        copy_output::verified_file(&folder.join(MANIFEST), &bytes)?;
        let loaded = open(folder)?;
        if loaded.review.project != archive.review.project
            || loaded.review.bytes != archive.review.bytes
            || loaded.original != archive.original
            || loaded.whole.as_ref() != Some(self)
        {
            return Err(STALE.into());
        }
        Ok(())
    }
}

pub(super) fn capture(folder: &Path, slot: &str, side: usize, files: &Files) -> Result<()> {
    let root = folder
        .join([APPLIED, BASE].get(side).ok_or(STALE)?)
        .join(slot);
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    for (name, bytes) in files {
        copy_output::verified_file(&root.join(name), bytes)?;
    }
    Ok(())
}

pub(in crate::save_project::archive) fn open(folder: &Path) -> Result<Archive> {
    let raw = copy_output::read_limited(folder, Path::new(MANIFEST), LIMIT)?;
    let record: Record = serde_json::from_slice(&raw).map_err(|_| "整槽清单格式无效")?;
    let data = record.read(folder)?;
    let file = &record.applied.name;
    // Present exactly the single-export tree to its native verifier.
    // The accepted list of native documents cannot reference a slot project.
    let temp = tempfile::Builder::new()
        .prefix("ctw-slot-review-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let root = temp.path();
    fs::create_dir(root.join(BASE)).map_err(|e| e.to_string())?;
    copy_output::verified_file(&root.join(&record.document.name), &data.document)?;
    copy_output::verified_file(&root.join(BASE).join(file), &data.files[file])?;
    copy_output::verified_file(&root.join(file), &data.applied)?;
    if let Some(old) = &data.earlier {
        fs::create_dir(root.join(added::EARLIER)).map_err(|e| e.to_string())?;
        copy_output::verified_file(&root.join(added::EARLIER).join(file), old)?;
    }
    let mut archive = Archive::read_single(root)?;
    if archive.review.revision != record.revision
        || archive.original != data.files[file]
        || archive.review.bytes != data.applied
    {
        return Err("整槽内容、原档与重建方案不一致".into());
    }
    temp.close().map_err(|e| e.to_string())?;
    archive.folder = folder.to_owned();
    archive.review.revision = digest(format!("slot-project/1:{}", record.sha256).as_bytes());
    archive.whole = Some(record);
    archive.recheck()?;
    Ok(archive)
}
