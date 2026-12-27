//! Export the confirmed single-cell subset of an applied layout into a
//! standalone world pair. No trial ID, path or prebuilt bytes come from IPC.
use super::*;
use crate::copy_output::{check_tree, read_limited, verified_file};
use crate::save_structures::plan::copy::unchanged;
use ctw_structure::save_objects::placement::place_copy;

pub(crate) mod removal;

const DIR: &str = "placement_copies";
const DOC: &str = "placement.json";
const KIND: &str = "ctw-object-placement/1";
const INVALID: &str = "对象副本与来源、布局或核对结果不一致";

fn files(file: &str) -> Result<[PathBuf; 2]> {
    if !is_save_file(file) || !file.to_ascii_lowercase().ends_with(".sav") || file.len() > 64 {
        return Err(INVALID.into());
    }
    Ok([
        Path::new("original").join(file),
        Path::new("applied").join(file),
    ])
}

struct Candidate {
    bytes: Vec<u8>,
    project: Value,
    revision: String,
}

impl Candidate {
    fn build(raw: &[u8], layout: layout::Layout) -> Result<Self> {
        let file = layout.doc["file"].as_str().ok_or(INVALID)?;
        files(file)?;
        let kind = layout.details["kind"].as_str().ok_or(INVALID)?;
        if !matches!(kind, "copy" | "batch") {
            return Err("模板还需要单独核对图层，目前只能保存对象布局".into());
        }
        if layout.details["skipped"] != json!([]) {
            return Err("这组布局有跳过的落点，请调整起点或数量后再另存".into());
        }
        crate::save_tables::check(raw, Some(file))?;
        let at = crate::save_tables::inventory_start(&crate::save_table(raw, false)?)?;
        let (bytes, proof) = place_copy(raw, at, &layout.targets)?;
        crate::save_tables::check(&bytes, Some(file))?;
        let stock = unchanged(raw, &bytes, false)?;
        let technologies = unchanged(raw, &bytes, true)?;
        let evidence = layout.details["rows"].as_array().ok_or(INVALID)?;
        if layout.doc["source_sha256"] != proof.restored_sha256
            || digest(raw) != proof.restored_sha256
            || evidence.len() != proof.rows.len()
            || layout.details["total"] != proof.original
            || layout.details["quests"] != proof.quests
            || layout.details["residents"] != proof.residents
            || evidence.iter().zip(&proof.rows).any(|(p, r)| {
                p["id"] != r.id
                    || p["position"]["serial"] != r.source
                    || p["to"] != json!([r.col, r.row])
            })
        {
            return Err(INVALID.into());
        }
        let origins = evidence.iter().map(|e| &e["from"]).collect::<Vec<_>>();
        let project = json!({"format":KIND,"file":file,"layout":layout.doc,"kind":kind,"origins":origins,
            "width":layout.details["width"],"height":layout.details["height"],
            "stock":stock,"technologies":technologies,"original_bytes":raw.len(),
            "result_bytes":bytes.len(),"result_sha256":digest(&bytes),
            "proof":proof,"loaded_in_game":false,"marker_origin":"copy"});
        let encoded = encode(&project)?;
        if encoded.len() > LIMIT {
            return Err("对象副本清单过大".into());
        }
        Ok(Self {
            bytes,
            project,
            revision: digest(&encoded),
        })
    }
    fn reply(&self, folder: Option<&Path>) -> Result<Value> {
        let mut result = json!({"ok":true,"isolated":true,"read_only":true,"loaded_in_game":false,
            "revision":self.revision,"project":self.project});
        if let Some(path) = folder {
            let [original, applied] = files(self.project["file"].as_str().ok_or(INVALID)?)?;
            removal::remember(path, &self.revision)?;
            result["path"] = json!(path);
            result["original_path"] = json!(path.join(original));
            result["save_path"] = json!(path.join(applied));
            result["project_path"] = json!(path.join(DOC));
        }
        Ok(result)
    }
}

fn process(
    root: &Path,
    id: &str,
    stamp: &str,
    publish: Option<(&Path, &str, &[PathBuf])>,
) -> Result<Value> {
    let session = storage::open(root, id)?;
    let (raw, layout) = session.placement_input(stamp)?;
    let candidate = Candidate::build(&raw, layout)?;
    session.check_placement(stamp)?;
    let mut result = if let Some((out, revision, excluded)) = publish {
        if candidate.revision != revision {
            return Err("预览内容已变化，请重新核对对象副本".into());
        }
        let names = files(&session.meta.file)?;
        let mut roots = excluded.to_vec();
        roots.push(root.into());
        let temp = copy_output::stage(&roots, out, ".place-")?;
        for sub in ["original", "applied"] {
            fs::create_dir(temp.path().join(sub)).map_err(io)?;
        }
        verified_file(&temp.path().join(DOC), &encode(&candidate.project)?)?;
        verified_file(&temp.path().join(&names[0]), &raw)?;
        verified_file(&temp.path().join(&names[1]), &candidate.bytes)?;
        check_tree(temp.path(), DOC, &names)?;
        session.check_placement(stamp)?;
        let folder = copy_output::finish(temp, out, "place")?;
        candidate.reply(Some(&folder))?
    } else {
        candidate.reply(None)?
    };
    result["id"] = json!(id);
    result["stamp"] = json!(stamp);
    Ok(result)
}

fn rebuild(raw: &[u8], project: &Value) -> Result<Candidate> {
    let doc = &project["layout"];
    if project["format"] != KIND
        || doc["format"] != layout::FORMAT
        || doc["file"] != project["file"]
        || !matches!(project["kind"].as_str(), Some("copy" | "batch"))
        || doc["selection"].get("template").is_some()
        || !doc["revision"].as_str().is_some_and(hash)
    {
        return Err(INVALID.into());
    }
    let file = project["file"].as_str().ok_or(INVALID)?;
    files(file)?;
    if doc["source_sha256"] != digest(raw) {
        return Err(INVALID.into());
    }
    let origin = layout::Layout::build(
        raw,
        file,
        layout::Selection::read(doc)?,
        doc["revision"].as_str().ok_or(INVALID)?,
    )?;
    if origin.doc != *doc {
        return Err(INVALID.into());
    }
    let candidate = Candidate::build(raw, origin)?;
    if candidate.project != *project {
        return Err(INVALID.into());
    }
    Ok(candidate)
}

fn verified_pair(folder: &Path) -> Result<(Vec<u8>, Candidate)> {
    plain(folder, true)?;
    let manifest = read_limited(folder, Path::new(DOC), LIMIT)?;
    let project: Value = serde_json::from_slice(&manifest).map_err(|_| INVALID)?;
    let names = files(project["file"].as_str().ok_or(INVALID)?)?;
    check_tree(folder, DOC, &names)?;
    let raw = read_limited(folder, &names[0], MAX_FILE)?;
    let candidate = rebuild(&raw, &project)?;
    if candidate.revision != digest(&manifest)
        || candidate.bytes != read_limited(folder, &names[1], MAX_FILE)?
    {
        return Err(INVALID.into());
    }
    check_tree(folder, DOC, &names)?;
    if manifest != read_limited(folder, Path::new(DOC), LIMIT)?
        || raw != read_limited(folder, &names[0], MAX_FILE)?
    {
        return Err("复核期间对象副本的原件或清单发生变化".into());
    }
    Ok((raw, candidate))
}

pub(crate) fn reopen(folder: &Path) -> Result<Value> {
    plain(folder, true)?;
    if folder.join(removal::MANIFEST).try_exists().map_err(io)? {
        return removal::reopen_result(folder);
    }
    verified_pair(folder)?.1.reply(Some(folder))
}

#[tauri::command(async)]
pub(crate) fn preview_slot_placement(id: String, stamp: String) -> Result<Value> {
    process(&crate::reports::output_dir(ROOT)?, &id, &stamp, None)
}

#[tauri::command(async)]
pub(crate) fn export_slot_placement(id: String, stamp: String, revision: String) -> Result<Value> {
    let root = crate::reports::output_dir(ROOT)?;
    let mut roots = excluded();
    roots.extend(crate::save_roots());
    roots.extend(crate::local_data::runtime_root());
    storage::allowed(&root, &roots)?;
    process(
        &root,
        &id,
        &stamp,
        Some((&crate::reports::output_dir(DIR)?, &revision, &roots)),
    )
}

#[tauri::command]
pub(crate) async fn open_saved_placement(window: tauri::Window) -> Result<Value> {
    #[cfg(windows)]
    {
        let owner = window.hwnd().map_err(|e| e.to_string())?.0 as usize;
        tauri::async_runtime::spawn_blocking(move || {
            let Some(folder) = copy_output::pick(owner, DIR, "选择新增或移除对象的副本目录")?
            else {
                return Ok(json!({"ok":false,"read_only":true,"cancelled":true}));
            };
            reopen(&folder)
        })
        .await
        .map_err(|e| e.to_string())?
    }
    #[cfg(not(windows))]
    {
        let _ = window;
        Err("此平台尚不支持目录选择".into())
    }
}

#[cfg(test)]
mod tests;
