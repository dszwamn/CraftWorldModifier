//! Each independent export already has an authoritative native manifest.
//! Reconstruct a one-part plan in memory. Never persist a second, potentially
//! conflicting copy of the user's edits or look the source up by slot number.
use super::{
    copy_output, digest, is_save_file, stable_file, Archive, Path, PathBuf, Plan, Provenance,
    Result, Review, Source, Value, BASE,
};

#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Inventory,
    Map,
    Objects,
    Resident,
    Gate,
}

impl Kind {
    pub(super) const ALL: [Self; 5] = [
        Self::Inventory,
        Self::Map,
        Self::Objects,
        Self::Resident,
        Self::Gate,
    ];

    pub(crate) const fn manifest(self) -> &'static str {
        match self {
            Self::Inventory => "inventory-project.json",
            Self::Map => "map-project.json",
            Self::Objects => "save-object-plan.json",
            Self::Resident => "resident-project.json",
            Self::Gate => "gate-project.json",
        }
    }

    fn limit(self) -> usize {
        match self {
            Self::Inventory => super::MAX_PLAN,
            Self::Map => 2 * 1024 * 1024,
            Self::Resident => 64 * 1024,
            Self::Objects => super::MAX_PLAN,
            Self::Gate => super::MAX_PLAN,
        }
    }

    fn tree(self, folder: &Path, name: &str) -> Result<()> {
        let files = [PathBuf::from(name), Path::new(BASE).join(name)];
        copy_output::check_tree(folder, self.manifest(), &files)
    }

    fn read(self, folder: &Path) -> Result<Vec<u8>> {
        copy_output::read_limited(folder, Path::new(self.manifest()), self.limit())
    }

    pub(super) fn open(self, folder: &Path) -> Result<Archive> {
        let manifest = self.read(folder)?;
        let doc: Value = serde_json::from_slice(&manifest).map_err(|_| "独立副本清单格式无效")?;
        let valid = |s: &str| s.to_ascii_lowercase().ends_with(".sav") && is_save_file(s);
        // The portable object selection intentionally contains no path or
        // filename. Exactly one numbered world must be present in original/.
        let name = if matches!(self, Self::Objects) {
            let base = folder.join(BASE);
            super::plain(&base, true).map_err(|_| "对象副本未保留原档，无法单独复核")?;
            let mut entries = std::fs::read_dir(&base).map_err(|e| e.to_string())?;
            let file = entries
                .next()
                .transpose()
                .map_err(|e| e.to_string())?
                .and_then(|e| e.file_name().into_string().ok())
                .filter(|s| valid(s))
                .ok_or("对象副本没有有效的世界文件名")?;
            if entries.next().is_some() {
                return Err("对象副本原档目录只能有一个世界文件".into());
            }
            file
        } else {
            doc["file"]
                .as_str()
                .filter(|s| valid(s))
                .ok_or("独立副本清单没有有效的世界文件名")?
                .to_owned()
        };
        if !folder.join(BASE).try_exists().map_err(|e| e.to_string())? {
            return Err(
                "未保留原档。若原存档内容未变，请从原页面导入清单，勾选“保留原档”后导出副本。"
                    .into(),
            );
        }
        self.tree(folder, &name)?;
        let original = stable_file(&folder.join(BASE).join(&name)).ok_or("无法读取保留原档")?;
        let hash = digest(&original);
        if doc["source_sha256"] != hash {
            return Err("保留原档与独立清单的摘要不符".into());
        }
        crate::save_tables::check(&original, Some(&name))?;
        let source = Source::retained(&name, &hash);
        let gate_doc = matches!(self, Self::Gate).then(|| doc.clone());
        let mut plan = Plan::default();
        match self {
            Self::Inventory => plan.inventory = Some(doc.clone()),
            Self::Map => plan.map = Some(doc.clone()),
            Self::Resident => plan.residents.push(doc.clone()),
            Self::Objects => plan.objects = Some(doc.clone()),
            Self::Gate => plan.gate = Some(doc.clone()),
        }
        // Rebuild verifies the entire native document, including material
        // dictionaries, template provenance and adjacent untouched fields.
        let mut review = Review::build(&source, &original, plan)?;
        if let Some(gate) = gate_doc {
            let valid_hash = |value: &Value| {
                value
                    .as_str()
                    .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            };
            if doc["format"] != "ctw-gate-copy/1"
                || doc["file"] != name
                || doc["source_sha256"] != hash
                || !valid_hash(&doc["copy_sha256"])
                || doc["changed_bytes"] != 6
                || doc["verified_rollback"] != true
                || doc["game_verified"] != false
                || doc["inventory_changed"] != false
                || !gate["serial"].is_u64()
                || gate["parts"]
                    .as_array()
                    .map_or(true, |parts| parts.len() != 5)
                || digest(&review.bytes) != doc["copy_sha256"]
                || review.project["gate"] != doc["after"]
            {
                return Err("传送门清单与重算后的五个部件不一致".into());
            }
        }
        review.revision = digest(
            format!(
                "{}:{}:{}",
                self.manifest(),
                digest(&manifest),
                review.revision
            )
            .as_bytes(),
        );
        let this = Archive {
            folder: folder.to_owned(),
            original,
            review,
            provenance: Provenance::Standalone(self, manifest),
            whole: None,
        };
        this.recheck()?;
        Ok(this)
    }

    pub(super) fn recheck(self, folder: &Path, name: &str, expected: &[u8]) -> Result<()> {
        self.tree(folder, name)?;
        if self.read(folder)? != expected {
            return Err("独立副本清单发生变化，请重新打开".into());
        }
        Ok(())
    }

    /// The original verification entry point accepts both export shapes.
    /// A retained original must itself reproduce the edited file.
    pub(crate) fn check_files(self, folder: &Path, name: &Path) -> Result<bool> {
        super::plain(folder, true)?;
        if folder.join(BASE).try_exists().map_err(|e| e.to_string())? {
            let reopened = self.open(folder)?;
            if reopened.review.project["file"].as_str().map(Path::new) != Some(name) {
                return Err("复核目录与所选世界文件名不符".into());
            }
            Ok(true)
        } else {
            copy_output::check_tree(folder, self.manifest(), [&name.to_owned()])?;
            Ok(false)
        }
    }

    /// Invoked only in the staging folder after the draft and edited file
    /// have been flushed. Do not publish a folder missing a usable baseline.
    pub(crate) fn retain(self, folder: &Path, name: &str, original: &[u8]) -> Result<()> {
        let base = folder.join(BASE);
        std::fs::create_dir(&base).map_err(|e| format!("无法保留原档：{e}"))?;
        copy_output::verified_file(&base.join(name), original)?;
        self.open(folder)?;
        Ok(())
    }
}
