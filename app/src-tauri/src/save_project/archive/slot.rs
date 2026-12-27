//! Isolated application of a verified one-world project to a complete slot.
//! Only a known source profile can be selected. The optional output is
//! always a new directory outside the game, original saves and backups.
use super::{
    added, chosen, copy_output, current, digest, is_save_file, json, plain, Archive, Path, PathBuf,
    Provenance, Result, Standalone, Value, BASE, MAX_PLAN,
};
use crate::save_snapshots::{review::rehearse_slot_files, valid_slot};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
};

mod portable;
pub(crate) mod session;
pub(super) use portable::open;
pub(super) const MANIFEST: &str = "slot-project.json";
const FORMAT: &str = "ctw-slot-project/1";
const APPLIED: &str = "applied";
const PLAN: &str = "plan";
const MAX_FILE: usize = 64 * 1024 * 1024;
const MAX_PAIR: usize = 256 * 1024 * 1024;
const MAX_COUNT: usize = 512;
const STALE: &str = "来源槽位或副本已变化，请重新核对整槽";
type Files = BTreeMap<String, Vec<u8>>;

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Entry {
    name: String,
    size: usize,
    sha256: String,
}

impl Entry {
    fn new(name: &str, data: &[u8]) -> Self {
        Self {
            name: name.into(),
            size: data.len(),
            sha256: digest(data),
        }
    }
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Record {
    format: String,
    slot: String,
    revision: String,
    files: Vec<Entry>,
    applied: Entry,
    document: Entry,
    earlier: Option<Entry>,
    rehearsal_only: bool,
    loaded_in_game: bool,
    sha256: String,
}

fn complete(files: &Files, name: &str) -> Result<()> {
    if files.len() > MAX_COUNT
        || !files.contains_key(name)
        || !["info", "game1.sav"].iter().all(|key| {
            files
                .iter()
                .any(|(k, v)| k.eq_ignore_ascii_case(key) && !v.is_empty())
        })
    {
        return Err("整槽演练需要非空的 info、主世界和原档对应的世界文件".into());
    }
    let mut names = BTreeSet::new();
    for (file, data) in files {
        if !is_save_file(file) || !names.insert(file.to_ascii_lowercase()) || data.len() > MAX_FILE
        {
            return Err("槽位文件名、大小异常或文件重复".into());
        }
        if file.to_ascii_lowercase().ends_with(".sav") && data.len() < 8 {
            return Err("槽位中有不完整的世界文件".into());
        }
    }
    Ok(())
}

fn read_slot(folder: &Path, name: &str, original: &[u8], candidate: usize) -> Result<Files> {
    plain(folder.parent().ok_or(STALE)?, true)?;
    plain(folder, true)?;
    let mut files = Files::new();
    // Tally the aggregate size before reading each file. Both complete
    // outputs, including unchanged backups and other worlds, count here.
    let mut left = MAX_PAIR.checked_sub(candidate).ok_or("方案过大")?;
    for child in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let key = child
            .map_err(|e| e.to_string())?
            .file_name()
            .into_string()
            .map_err(|_| "整槽存在不可识别的文件名")?;
        if !is_save_file(&key) || files.len() >= MAX_COUNT {
            return Err("槽位包含其他文件、子目录或条目过多，不能确认完整范围".into());
        }
        let copies = if key == name { 1 } else { 2 };
        let data = copy_output::read_limited(folder, Path::new(&key), MAX_FILE.min(left / copies))?;
        left -= data.len() * copies;
        if files.insert(key, data).is_some() {
            return Err(STALE.into());
        }
    }
    complete(&files, name)?;
    if files[name] != original {
        return Err(STALE.into());
    }
    Ok(files)
}

impl Record {
    fn create(slot: &str, files: &Files, archive: &Archive) -> Result<Self> {
        let file = archive.review.project["file"].as_str().ok_or(STALE)?;
        complete(files, file)?;
        if archive.whole.is_some() || files[file] != archive.original || !valid_slot(slot) {
            return Err(STALE.into());
        }
        let (manifest, raw, earlier) = match &archive.provenance {
            Provenance::Project => (
                super::MANIFEST,
                serde_json::to_vec(&archive.review.project).map_err(|e| e.to_string())?,
                None,
            ),
            Provenance::Standalone(kind, bytes) => (kind.manifest(), bytes.clone(), None),
            Provenance::Added(a) => (
                added::MANIFEST,
                a.manifest.clone(),
                Some(Entry::new(file, &a.earlier)),
            ),
        };
        let mut record = Self {
            format: FORMAT.into(),
            slot: slot.into(),
            revision: archive.review.revision.clone(),
            files: files.iter().map(|(n, b)| Entry::new(n, b)).collect(),
            applied: Entry::new(file, &archive.review.bytes),
            document: Entry::new(manifest, &raw),
            earlier,
            rehearsal_only: true,
            loaded_in_game: false,
            sha256: String::new(),
        };
        record.sha256 = record.checksum()?;
        record.validate()?;
        Ok(record)
    }
    fn checksum(&self) -> Result<String> {
        let fields = (
            &self.format,
            &self.slot,
            &self.revision,
            &self.files,
            &self.applied,
            &self.document,
            &self.earlier,
            self.rehearsal_only,
            self.loaded_in_game,
        );
        Ok(digest(
            &serde_json::to_vec(&fields).map_err(|e| e.to_string())?,
        ))
    }
    pub(super) fn info(&self) -> Value {
        json!({"slot":self.slot,"files":self.files,"applied":self.applied,
            "sha256":self.sha256,"rehearsal_only":true,"loaded_in_game":false})
    }
    fn receipt(&self, revision: &str, result: &Value) -> Result<Value> {
        let before = self
            .files
            .iter()
            .find(|e| e.name == self.applied.name)
            .ok_or(STALE)?;
        if result["ok"] != true
            || result["read_only"] != true
            || result["rehearsal_only"] != true
            || result["loaded_in_game"] != false
            || result["revision"] != revision
            || result["restored"] != self.files.len()
            || result["returned"] != self.files.len()
        {
            return Err("整槽演练的文件数或状态不符".into());
        }
        Ok(
            json!({"ok":true,"read_only":true,"revision":revision,"file":self.applied.name,
            "rehearsal_only":true,"loaded_in_game":false,"whole_slot":self.info(),
            "applied":self.applied,"returned":before,"unchanged":self.files.len()-1}),
        )
    }
    /// The picker and a saved session both produce the same portable record.
    /// Neither caller commits its staging directory until it rechecks its source.
    fn stage_pair(&self, archive: &Archive, files: Files, folder: Option<&Path>) -> Result<Value> {
        let revision = &archive.review.revision;
        let report = rehearse_slot_files(
            &self.applied.name,
            files,
            &archive.review.bytes,
            revision,
            |side, files| {
                if let Some(dest) = folder {
                    portable::capture(dest, &self.slot, side, files)?;
                }
                Ok(())
            },
        )?;
        let receipt = self.receipt(revision, &report)?;
        if let Some(dest) = folder {
            self.seal(dest, archive)?;
        }
        Ok(receipt)
    }
    pub(super) fn replay(&self, archive: &Archive) -> Result<Value> {
        let revision = &archive.review.revision;
        let data = self.read(&archive.folder)?;
        let report = rehearse_slot_files(
            &self.applied.name,
            data.files,
            &archive.review.bytes,
            revision,
            |_, _| Ok(()),
        )?;
        archive.recheck()?;
        if chosen(revision)? != archive.folder {
            return Err(STALE.into());
        }
        self.receipt(revision, &report)
    }
}

struct Source {
    folder: PathBuf,
    stamp: String,
    record: Record,
    files: Files,
}
impl Source {
    fn load(root: &Path, slot: &str, archive: &Archive) -> Result<Self> {
        if !valid_slot(slot) {
            return Err(STALE.into());
        }
        let folder = root.join(slot);
        let name = archive.review.project["file"].as_str().ok_or(STALE)?;
        let files = read_slot(&folder, name, &archive.original, archive.review.bytes.len())?;
        let record = Record::create(slot, &files, archive)?;
        let stamp =
            digest(&serde_json::to_vec(&(root, &record.sha256)).map_err(|e| e.to_string())?);
        let this = Self {
            folder,
            stamp,
            record,
            files,
        };
        this.check(archive)?;
        Ok(this)
    }
    fn check(&self, archive: &Archive) -> Result<()> {
        if read_slot(
            &self.folder,
            &self.record.applied.name,
            &archive.original,
            archive.review.bytes.len(),
        )? != self.files
        {
            return Err(STALE.into());
        }
        Ok(())
    }
}

fn matching(archive: &Archive, roots: &[PathBuf]) -> Result<Value> {
    if archive.whole.is_some() {
        return Err("该目录已保留完整槽位，可直接演练回退".into());
    }
    let file = archive.review.project["file"].as_str().ok_or(STALE)?;
    let mut choices = Vec::new();
    let mut skipped = 0;
    for path in crate::save_map::paths(roots) {
        if path.file_name().and_then(|v| v.to_str()) != Some(file)
            || path
                .metadata()
                .ok()
                .is_none_or(|m| m.len() != archive.original.len() as u64)
            || crate::save_map::stable_file(&path).as_ref() != Some(&archive.original)
        {
            continue;
        }
        let folder = path.parent().ok_or(STALE)?;
        let slot = folder.file_name().and_then(|v| v.to_str()).ok_or(STALE)?;
        let profile = folder.parent().ok_or(STALE)?;
        match Source::load(profile, slot, archive) {
            Ok(source) => choices.push(
                json!({"profile":profile,"stamp":source.stamp,"whole_slot":source.record.info()}),
            ),
            Err(_) => skipped += 1,
        }
    }
    archive.recheck()?;
    Ok(
        json!({"ok":true,"read_only":true,"revision":archive.review.revision,
        "file":file,"choices":choices,"skipped":skipped}),
    )
}

#[tauri::command(async)]
pub(crate) fn preview_project_slots(revision: String) -> Result<Value> {
    let archive = current(&revision)?;
    let report = matching(&archive, &crate::save_roots())?;
    if chosen(&revision)? != archive.folder {
        return Err(STALE.into());
    }
    Ok(report)
}

fn run(
    archive: &Archive,
    roots: &[PathBuf],
    profile: &str,
    slot: &str,
    stamp: &str,
    output: Option<&Path>,
) -> Result<Value> {
    let revision = &archive.review.revision;
    if archive.whole.is_some() || !valid_slot(slot) || stamp.len() != 64 {
        return Err(STALE.into());
    }
    let root = roots
        .iter()
        .find(|v| v.to_str() == Some(profile))
        .ok_or(STALE)?;
    let mut source = Source::load(root, slot, archive)?;
    if source.stamp != stamp {
        return Err(STALE.into());
    }
    let record = &source.record;
    let mut excluded = roots.to_vec();
    excluded.extend(crate::save_backup_root());
    excluded.extend(crate::local_data::file_root());
    excluded.push(archive.folder.clone());
    let stage = output
        .map(|out| copy_output::stage(&excluded, out, ".slot-project-"))
        .transpose()?;
    let folder = stage.as_ref().map(|s| s.path());
    let mut receipt = record.stage_pair(archive, std::mem::take(&mut source.files), folder)?;
    let fresh = Source::load(root, slot, archive)?;
    if fresh.stamp != stamp || fresh.record != source.record {
        return Err(STALE.into());
    }
    archive.recheck()?;
    if chosen(revision)? != archive.folder {
        return Err(STALE.into());
    }
    if let (Some(staging), Some(out)) = (stage, output) {
        receipt["path"] = json!(copy_output::finish(staging, out, "slot-project")?);
    }
    Ok(receipt)
}

#[tauri::command(async)]
pub(crate) fn rehearse_project_slot(
    revision: String,
    profile: String,
    slot: String,
    stamp: String,
    retain: bool,
) -> Result<Value> {
    let archive = current(&revision)?;
    let output = retain
        .then(|| crate::reports::output_dir("save_projects"))
        .transpose()?;
    run(
        &archive,
        &crate::save_roots(),
        &profile,
        &slot,
        &stamp,
        output.as_deref(),
    )
}

#[cfg(test)]
pub(crate) mod tests;
