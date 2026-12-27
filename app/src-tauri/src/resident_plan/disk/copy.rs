//! Apply reviewed resident edits and the corresponding stock balance together.
//! If any edit cannot be represented the whole plan stays a rehearsal.
use super::{digest, hash, json, review, Plan, Read, Result, Source, Value};
use crate::save_project::archive::{Standalone, BASE};
use crate::{copy_output, inventory_copy, reports, save_tables};
use ctw_structure::save_objects::residents;
use std::path::{Path, PathBuf};

const FOLDER: &str = "resident_copies";
const MANIFEST: &str = Standalone::Resident.manifest();
const FORMAT: &str = "ctw-resident-copy/1";
const GEAR_FORMAT: &str = "ctw-resident-copy/2";
const FLEX_FORMAT: &str = "ctw-resident-copy/3";

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Document {
    format: String,
    file: String,
    source_sha256: String,
    serial: u32,
    changes: Vec<Edit>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    equipment: Vec<Gear>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    inventory: Vec<inventory_copy::Change>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    length_delta: Option<i64>,
    copy_sha256: String,
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Gear {
    key: String,
    #[serde(deserialize_with = "serde::Deserialize::deserialize")]
    before: Option<String>,
    #[serde(deserialize_with = "serde::Deserialize::deserialize")]
    after: Option<String>,
}

#[derive(serde::Serialize, serde::Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Edit {
    id: String,
    #[serde(deserialize_with = "serde::Deserialize::deserialize")]
    before: Option<f64>,
    #[serde(deserialize_with = "serde::Deserialize::deserialize")]
    requested: Option<f64>,
    #[serde(deserialize_with = "serde::Deserialize::deserialize")]
    after: Option<f64>,
}

pub(super) struct Candidate {
    bytes: Vec<u8>,
    document: Document,
    revision: String,
}

impl Candidate {
    pub(super) fn import(source: &Source, read: &Read, text: &str) -> Result<Plan> {
        Ok(Self::replay(source, read, text)?.0)
    }
    fn replay(source: &Source, read: &Read, text: &str) -> Result<(Plan, Self)> {
        if text.len() > 64 * 1024 {
            return Err("居民清单过大".into());
        }
        // WebView JSON.stringify emits 0 for 0.0. Decode both forms to
        // the same numeric fields before the full, exact comparison.
        let doc: Document = serde_json::from_str(text).map_err(|_| "居民清单格式异常")?;
        if doc.changes.is_empty() && doc.equipment.is_empty()
            || doc.changes.len() > 32
            || doc.equipment.len() > 8
            || doc.inventory.len() > 16
        {
            return Err("居民清单内容异常".into());
        }
        let plan = Plan {
            equipment: doc
                .equipment
                .iter()
                .map(|g| (g.key.clone(), g.after.clone()))
                .collect(),
            skills: doc
                .changes
                .iter()
                .map(|item| (item.id.clone(), item.requested))
                .collect(),
        };
        if let Some(reason) = restriction(read, &plan) {
            return Err(format!("居民 #{} · {reason}", read.row.serial));
        }
        let copy =
            Self::build(source, read, &plan)?.ok_or("无法从该居民的技能、装备和库存复算清单")?;
        if doc != copy.document {
            return Err("居民清单、来源、目标或摘要与当前选择不符".into());
        }
        Ok((plan, copy))
    }
    pub(super) fn build(source: &Source, read: &Read, plan: &Plan) -> Result<Option<Self>> {
        if plan.skills.is_empty() && plan.equipment.is_empty() {
            return Ok(None);
        }
        if plan
            .skills
            .iter()
            .any(|(id, _)| !super::PERSONAL_SKILL_TITLES.iter().any(|x| x.0 == id))
        {
            return Ok(None);
        }
        if read.frame.inspect(plan)?.len() != plan.skills.len() + plan.equipment.len() {
            return Ok(None);
        }
        let mut edits = Vec::new();
        let mut changes = Vec::new();
        for (id, target) in &plan.skills {
            let before = read.frame.skills.get(id).copied();
            let after = target.map(|x| x as f32);
            if target.is_some_and(|n| n != 0. && n as f32 == 0.)
                || after == before.map(|n| n as f32)
            {
                return Ok(None);
            }
            edits.push((id.as_str(), before.map(|n| n as f32), after));
            changes.push(Edit {
                id: id.clone(),
                before,
                requested: *target,
                after: after.map(f64::from),
            });
        }
        let serial = read.row.serial;
        let mut equipment = Vec::new();
        for (key, after) in &plan.equipment {
            let slot = read
                .frame
                .slots
                .iter()
                .find(|s| s.key == *key)
                .ok_or("装备槽不存在")?;
            equipment.push(Gear {
                key: key.clone(),
                before: slot.current.clone(),
                after: after.clone(),
            });
        }
        if restriction(read, plan).is_some() {
            return Ok(None);
        }
        let Some(inventory) = read.frame.rehearse(plan)?.inventory_changes() else {
            return Ok(None);
        };
        let stock_copy = inventory_copy::balanced_copy(&read.raw, source, &inventory)?;
        let gear = equipment
            .iter()
            .map(|g| {
                (
                    g.key.as_str(),
                    g.before.as_deref().unwrap_or(""),
                    g.after.as_deref().unwrap_or(""),
                )
            })
            .collect::<Vec<_>>();
        let patch = residents::RosterPatch::personal(&stock_copy, serial, &gear, &edits)?;
        let bytes = patch.apply(&stock_copy)?;
        if bytes.len() > 64 * 1024 * 1024 {
            return Err("副本超出存档大小限制".into());
        }
        save_tables::check(&bytes, Some(source.file()))?;
        let delta = bytes.len() as i64 - read.raw.len() as i64;
        let flexible = delta != 0
            || changes
                .iter()
                .any(|s| s.before.is_none() || s.after.is_none());
        if !equipment.is_empty() || flexible {
            let undo = patch.revert(&bytes)?;
            for tech in [false, true] {
                let a = crate::save_table(&stock_copy, tech)?;
                let b = crate::save_table(&bytes, tech)?;
                if a.len() != b.len()
                    || a.iter().zip(&b).any(|(a, b)| {
                        a.id != b.id
                            || a.value != b.value
                            || a.progress.to_bits() != b.progress.to_bits()
                            || patch.translate(a.payload) != Ok(b.payload)
                    })
                {
                    return Err("居民副本的库存或科技内容不一致".into());
                }
            }
            let reverse = inventory
                .iter()
                .map(|item| inventory_copy::Change {
                    id: item.id.clone(),
                    before: item.after,
                    after: item.before,
                })
                .collect::<Vec<_>>();
            let candidate = Source::retained(source.file(), &digest(&undo));
            let restored = inventory_copy::balanced_copy(&undo, &candidate, &reverse)?;
            if restored != read.raw
                || ctw_structure::quest_log::parse(&bytes)?
                    != ctw_structure::quest_log::parse(&read.raw)?
            {
                return Err("装备副本的任务记录或整份文件回退不一致".into());
            }
        }
        let document = Document {
            format: if flexible {
                FLEX_FORMAT
            } else if equipment.is_empty() {
                FORMAT
            } else {
                GEAR_FORMAT
            }
            .into(),
            file: source.file().into(),
            source_sha256: source.sha256().into(),
            serial,
            changes,
            equipment,
            inventory,
            length_delta: flexible.then_some(delta),
            copy_sha256: digest(&bytes),
        };
        let revision = hash(&(source, &document))?;
        Ok(Some(Self {
            bytes,
            document,
            revision,
        }))
    }
    pub(super) fn summary(&self) -> Value {
        json!({"revision":self.revision,"document":self.document,"verified_rollback":true})
    }
    pub(super) fn verify(&self, folder: &Path, source: &Source) -> Result<bool> {
        let file = PathBuf::from(source.file());
        let kept = Standalone::Resident.check_files(folder, &file)?;
        let doc = copy_output::read_limited(folder, Path::new(MANIFEST), 64 * 1024)?;
        if doc != serde_json::to_vec_pretty(&self.document).map_err(|e| e.to_string())? {
            return Err("居民清单与预览不一致".into());
        }
        let bytes = copy_output::read_limited(folder, &file, self.bytes.len())?;
        if bytes != self.bytes {
            return Err("居民副本与复算结果不一致".into());
        }
        Ok(kept)
    }
    pub(super) fn export(
        &self,
        roots: &[PathBuf],
        source: &Source,
        out: &Path,
        keep: bool,
    ) -> Result<Value> {
        let mut excluded = roots.to_vec();
        excluded.extend(crate::save_backup_root());
        excluded.extend(crate::local_data::file_root());
        let temp = copy_output::stage(&excluded, out, ".resident-")?;
        let doc = serde_json::to_vec_pretty(&self.document).map_err(|e| e.to_string())?;
        copy_output::verified_file(&temp.path().join(MANIFEST), &doc)?;
        copy_output::verified_file(&temp.path().join(source.file()), &self.bytes)?;
        self.verify(temp.path(), source)?;
        if keep {
            Standalone::Resident.retain(temp.path(), source.file(), &source.read(roots)?)?;
        }
        source.read(roots)?;
        let path = copy_output::finish(temp, out, "resident")?;
        Ok(
            json!({"ok":true,"read_only":true,"executed":false,"copy":self.summary(),
            "original_path":keep.then(||path.join(BASE).join(source.file())),
            "save_path":path.join(source.file()),"project_path":path.join(MANIFEST)}),
        )
    }
}

/// Recheck an embedded manifest against its original world. The caller
/// reconciles each resident's stock delta with all other selected residents.
pub(crate) fn recover_person(
    source: &Source,
    original: &[u8],
    row: &residents::Resident,
    classes: &super::capacity::GearCatalog,
    doc: &Value,
) -> Result<(Vec<u8>, Vec<inventory_copy::Change>)> {
    let read = Read {
        key: super::key(source, row.serial)?,
        frame: super::frame(original, row, classes)?,
        row: row.clone(),
        raw: original.to_owned(),
    };
    let (_, candidate) = Candidate::replay(source, &read, &doc.to_string())?;
    Ok((candidate.bytes, candidate.document.inventory))
}

pub(super) fn restriction(read: &Read, plan: &Plan) -> Option<&'static str> {
    for (key, _) in &plan.equipment {
        if read.row.reserved_slot(key) {
            return Some("所选装备槽有附属值，副本保留原装备。");
        }
        let Some((_, old)) = read.row.equipment.iter().find(|(k, _)| *k == key) else {
            return Some("所选装备槽无法复核。");
        };
        if old != &old.to_ascii_lowercase() {
            return Some("装备标识的大小写需要单独核实。");
        }
    }
    read.frame.pack.as_ref()?.restriction(&read.row, plan)
}

fn checked(
    source: &Source,
    serial: u32,
    stamp: &str,
    plan: Plan,
    revision: &str,
    expected: &str,
) -> Result<Candidate> {
    let read = Read::current(source, serial)?;
    let result = review(&read.key, stamp, None, &read.frame, plan.clone(), None)?;
    if result["revision"] != revision || result["plan"] != json!(&plan) {
        return Err("原居民、技能或方案已变化，请重新核对".into());
    }
    let copy = Candidate::build(source, &read, &plan)?
        .ok_or("当前条件无法生成完整的居民副本，请检查技能、装备和库存")?;
    if copy.revision != expected {
        return Err("居民副本与预览不符，请重新核对".into());
    }
    Ok(copy)
}

/// Reuse the same binding to the resident, wardrobe, inventory and exact
/// preview as a standalone export. Do not materialize an intermediate file.
pub(crate) fn for_session(
    source: &Source,
    serial: u32,
    stamp: &str,
    plan: Plan,
    revision: &str,
    expected: &str,
) -> Result<(Value, Vec<u8>)> {
    let c = checked(source, serial, stamp, plan, revision, expected)?;
    Ok((json!(c.document), c.bytes))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn export_saved_resident_copy(
    source: Source,
    serial: u32,
    stamp: String,
    plan: Plan,
    revision: String,
    copy_revision: String,
    keep_original: Option<bool>,
) -> Value {
    super::response((|| {
        let copy = checked(&source, serial, &stamp, plan, &revision, &copy_revision)?;
        copy.export(
            &crate::save_roots(),
            &source,
            &reports::output_dir(FOLDER)?,
            keep_original.unwrap_or(false),
        )
    })())
}

#[tauri::command(rename_all = "snake_case")]
pub(crate) async fn verify_saved_resident_copy(
    window: tauri::Window,
    source: Source,
    serial: u32,
    stamp: String,
    plan: Plan,
    revision: String,
    copy_revision: String,
) -> Value {
    #[cfg(windows)]
    {
        let owner = match window.hwnd() {
            Ok(h) => h.0 as usize,
            Err(e) => return super::response(Err(e.to_string())),
        };
        let result = tauri::async_runtime::spawn_blocking(move || {
            let Some(path) = copy_output::pick(
                owner,
                FOLDER,
                "选择含有 resident-project.json 的居民副本目录",
            )?
            else {
                return Ok(json!({"ok":false,"cancelled":true,"read_only":true}));
            };
            let copy = checked(&source, serial, &stamp, plan, &revision, &copy_revision)?;
            let kept = copy.verify(&path, &source)?;
            source.read(&crate::save_roots())?;
            Ok(
                json!({"ok":true,"read_only":true,"executed":false,"copy":copy.summary(),
                "original_path":kept.then(||path.join(BASE).join(source.file())),
                "project_path":path.join(MANIFEST),"save_path":path.join(source.file())}),
            )
        })
        .await;
        super::response(result.unwrap_or_else(|e| Err(e.to_string())))
    }
    #[cfg(not(windows))]
    {
        let _ = (window, source, serial, stamp, plan, revision, copy_revision);
        super::response(Err("当前平台不支持选择目录".into()))
    }
}
