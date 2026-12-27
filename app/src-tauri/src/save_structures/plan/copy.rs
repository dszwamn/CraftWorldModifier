//! Whole-file copies are opt-in for a manual selection. The adjacent plan
//! remains a standard, portable selection, with neither raw records nor paths.
use super::{build, digest, reports, save_objects, Plan, Result, Selected, Selection};
use crate::save_project::archive::{Standalone, BASE};
use crate::{copy_output, save_table, save_tables};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const FOLDER: &str = "object_copies";
const MANIFEST: &str = Standalone::Objects.manifest();

struct Candidate {
    bytes: Vec<u8>,
    manifest: Vec<u8>,
    file: PathBuf,
    summary: Value,
}

pub(crate) fn unchanged(raw: &[u8], copy: &[u8], tech: bool) -> Result<usize> {
    let a = save_table(raw, tech)?;
    let b = save_table(copy, tech)?;
    let size = if tech { 22 } else { 14 };
    if a.is_empty()
        || a.len() != b.len()
        || a.iter().zip(&b).any(|(old, new)| {
            old.id != new.id
                || old.value != new.value
                || old.progress.to_bits() != new.progress.to_bits()
                || raw[old.payload..old.payload + size] != copy[new.payload..new.payload + size]
        })
    {
        return Err("对象操作后库存或科技表发生了非预期变化".into());
    }
    Ok(a.len())
}

impl Candidate {
    fn build(raw: &[u8], source: &Selected, serials: &[u32]) -> Result<Self> {
        save_tables::check(raw, Some(&source.file))?;
        let (bytes, proof) = save_objects::remove_copy(raw, serials)?;
        if proof.restored_sha256 != source.sha256 || raw.len() as u64 != source.size {
            return Err("对象副本回退结果与原档不一致".into());
        }
        save_tables::check(&bytes, Some(&source.file))?;
        let stock = unchanged(raw, &bytes, false)?;
        let technologies = unchanged(raw, &bytes, true)?;
        let (plan, ordered) = build(
            raw,
            source.modified_ms,
            Selection::Picked {
                serials: serials.to_vec(),
            },
        )?;
        let manifest = serde_json::to_string(&plan).map_err(|e| e.to_string())?;
        if Plan::parse(&manifest)? != plan || proof.removed != ordered.len() {
            return Err("对象副本与保存的勾选方案不一致".into());
        }
        let hash = digest(&bytes);
        let revision = digest(
            &serde_json::to_vec(&(source, &plan.sha256, &hash, &proof, stock, technologies))
                .map_err(|e| e.to_string())?,
        );
        let summary = json!({"ready":true, "source_sha256":source.sha256,"copy_sha256":hash,
            "plan_sha256":plan.sha256,"serials":ordered,"proof":proof,"revision":revision,
            "inventory":stock,"technology":technologies,"size":bytes.len()});
        Ok(Self {
            bytes,
            manifest: manifest.into_bytes(),
            file: source.file.clone().into(),
            summary,
        })
    }

    fn checked(
        roots: &[PathBuf],
        source: &Selected,
        serials: &[u32],
        revision: &str,
    ) -> Result<Self> {
        let raw = source.read(roots)?;
        let candidate = Self::build(&raw, source, serials)?;
        if candidate.summary["revision"] != revision {
            return Err("存档、勾选对象或副本预览发生变化，请重新演练".into());
        }
        Ok(candidate)
    }

    fn verify(&self, dir: &Path) -> Result<bool> {
        let kept = Standalone::Objects.check_files(dir, &self.file)?;
        if copy_output::read_limited(dir, Path::new(MANIFEST), self.manifest.len())?
            != self.manifest
            || copy_output::read_limited(dir, &self.file, self.bytes.len())? != self.bytes
        {
            return Err("对象方案或存档副本与原档复算结果不同".into());
        }
        Ok(kept)
    }

    fn receipt(&self, dir: &Path, kept: bool) -> Value {
        json!({"ok":true,"read_only":true,"live":false,"executed":false,
            "ownership_confirmed":false,"can_delete":false,"whole_copy":self.summary,
            "original_path":kept.then(||dir.join(BASE).join(&self.file)),
            "save_path":dir.join(&self.file),"plan_path":dir.join(MANIFEST)})
    }

    fn export(
        &self,
        roots: &[PathBuf],
        source: &Selected,
        out: &Path,
        keep: bool,
    ) -> Result<Value> {
        let mut excluded = roots.to_vec();
        excluded.extend(crate::save_backup_root());
        excluded.extend(crate::local_data::file_root());
        let temp = copy_output::stage(&excluded, out, ".objects-")?;
        copy_output::verified_file(&temp.path().join(MANIFEST), &self.manifest)?;
        copy_output::verified_file(&temp.path().join(&self.file), &self.bytes)?;
        self.verify(temp.path())?;
        if keep {
            Standalone::Objects.retain(temp.path(), &source.file, &source.read(roots)?)?;
        }
        source.read(roots)?;
        let dir = copy_output::finish(temp, out, "objects")?;
        Ok(self.receipt(&dir, keep))
    }
}

pub(in crate::save_structures) fn preview(raw: &[u8], source: &Selected, serials: &[u32]) -> Value {
    match Candidate::build(raw, source, serials) {
        Ok(candidate) => candidate.summary,
        Err(reason) => {
            let blocked = save_objects::removal_protection(raw, serials).unwrap_or_default();
            json!({"ready":false,"reason":reason,"blocked":blocked})
        }
    }
}

/// Only records actually reviewed for removal can be applied to a working
/// world. A rectangle, a room or a copy projection is not a removal ticket.
pub(crate) fn for_session(
    roots: &[PathBuf],
    source: &Selected,
    serials: &[u32],
    revision: &str,
) -> Result<(Value, Vec<u8>)> {
    let c = Candidate::checked(roots, source, serials, revision)?;
    if c.summary["serials"] != json!(serials) {
        return Err("选择顺序与核对结果不一致".into());
    }
    let doc = serde_json::from_slice(&c.manifest).map_err(|e| e.to_string())?;
    Ok((doc, c.bytes))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn export_save_object_copy(
    source: Selected,
    serials: Vec<u32>,
    revision: String,
    keep_original: Option<bool>,
) -> Result<Value> {
    let roots = crate::save_roots();
    let copy = Candidate::checked(&roots, &source, &serials, &revision)?;
    copy.export(
        &roots,
        &source,
        &reports::output_dir(FOLDER)?,
        keep_original.unwrap_or(false),
    )
}

#[tauri::command]
pub(crate) async fn verify_save_object_copy(
    window: tauri::Window,
    source: Selected,
    serials: Vec<u32>,
    revision: String,
) -> Result<Value> {
    #[cfg(windows)]
    {
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
        tauri::async_runtime::spawn_blocking(move || {
            let Some(dir) = copy_output::pick(
                owner,
                FOLDER,
                "选择包含 save-object-plan.json 的对象副本目录",
            )?
            else {
                return Ok(json!({"ok":false,"read_only":true,"cancelled":true}));
            };
            let roots = crate::save_roots();
            let copy = Candidate::checked(&roots, &source, &serials, &revision)?;
            let kept = copy.verify(&dir)?;
            source.read(&roots)?;
            Ok(copy.receipt(&dir, kept))
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = (window, source, serials, revision);
        Err("当前平台不支持选择目录".into())
    }
}

#[cfg(test)]
mod tests;
