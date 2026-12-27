//! F039. Spell definition copies are independent XML projects. A selection
//! can never identify a live spell or an arbitrary file system destination.
use crate::{
    copy_output, reports,
    save_snapshots::{digest, plain},
    xml_copy::{self, read, reply, using_root},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(crate) mod duration;
#[cfg(test)]
mod tests;
mod xml;
type Result<T> = std::result::Result<T, String>;
const MANIFEST: &str = "magic-project.json";
pub(crate) const FORMAT: &str = "ctw-magic-copy/1";
const FOLDER: &str = "magic_copies";
const MAX_INPUT: usize = 48 * 1024 * 1024;
const MAX_DOC: usize = 2 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    file: String,
    file_revision: String,
    index: usize,
    item: String,
    spell: String,
    field: String,
    before: String,
    after: String,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct FileRecord {
    file: String,
    original: String,
    copy: String,
    fields: usize,
    bytes: usize,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct Project {
    format: String,
    changes: Vec<Change>,
    files: Vec<FileRecord>,
}

struct Preview {
    project: Project,
    revision: String,
    outputs: BTreeMap<PathBuf, Vec<u8>>,
}

pub(crate) fn collection_radius(root: &Path) -> Option<u32> {
    let table = catalog(root).ok()?;
    let mut items = table["rows"]
        .as_array()?
        .iter()
        .filter(|r| r["item"] == "mcollect" && r["spell"] == "magic_collect");
    let row = items.next()?;
    if items.next().is_some() {
        return None;
    }
    let field = row["fields"]
        .as_array()?
        .iter()
        .find(|v| v["name"] == "radius" && v["kind"] == "int" && v["reason"].is_null())?;
    field["value"]
        .as_str()?
        .parse::<u32>()
        .ok()
        .filter(|n| (1..=512).contains(n))
}

fn catalog(root: &Path) -> Result<Value> {
    let paths = xml_copy::files(root, "items")?;
    let mut left = MAX_INPUT;
    let mut rows = vec![];
    let mut unique = BTreeSet::new();
    let mut fields = 0;
    for (file, rel) in &paths {
        let data = read(root, rel, left)?;
        left -= data.len();
        let hash = digest(&data);
        let sheet = xml::parse(&data).map_err(|e| format!("{file} · {e}"))?;
        for item in sheet.rows {
            unique.insert(item.spell);
            fields += item.fields.len();
            if fields > 20000 {
                return Err("法术参数数量异常".into());
            }
            let mut row = json!(item);
            row["file"] = json!(file);
            row["file_revision"] = json!(hash);
            rows.push(row);
        }
    }
    if rows.is_empty() {
        return Err("当前目录没有可识别的法术定义".into());
    }
    Ok(
        json!({"ok":true,"read_only":true,"files":paths.len(),"spells":unique.len(),
        "entries":rows.len(),"fields":fields,"rows":rows}),
    )
}

impl Preview {
    fn build(root: &Path, mut changes: Vec<Change>) -> Result<Self> {
        if changes.is_empty() || changes.len() > 4096 {
            return Err("清单需包含 1 至 4096 项法术参数".into());
        }
        changes.sort_by(|a, b| (&a.file, a.index, &a.field).cmp(&(&b.file, b.index, &b.field)));
        let mut groups = BTreeMap::<&str, Vec<&Change>>::new();
        for c in &changes {
            if c.file.len() > 768
                || c.file_revision.len() != 64
                || c.item.len() > 512
                || c.spell.len() > 128
                || c.field.len() > 64
                || c.before.len() > 32
                || c.after.len() > 32
            {
                return Err("法术条目格式异常".into());
            }
            groups.entry(&c.file).or_default().push(c);
        }
        let mut paths = xml_copy::files(root, "items")?;
        let mut outputs = BTreeMap::new();
        let mut files = Vec::new();
        let mut left = MAX_INPUT;
        for (file, items) in groups {
            let rel = paths.remove(file).ok_or("法术定义文件已不存在")?;
            let raw = read(root, &rel, left)?;
            left -= raw.len();
            let original = digest(&raw);
            if items.iter().any(|c| c.file_revision != original) {
                return Err(format!("{file} 已变化，请重新打开法术副本"));
            }
            let bytes = xml::parse(&raw)?.rewrite(&raw, &items)?;
            files.push(FileRecord {
                file: file.into(),
                original,
                copy: digest(&bytes),
                fields: items.len(),
                bytes: bytes.len(),
            });
            outputs.insert(rel, bytes);
        }
        let project = Project {
            format: FORMAT.into(),
            changes,
            files,
        };
        let body = serde_json::to_vec(&project).map_err(|e| e.to_string())?;
        let revision = digest(&body);
        let result = Self {
            project,
            revision,
            outputs,
        };
        if result.document().len() > MAX_DOC {
            return Err("法术清单超过 2 MiB".into());
        }
        result.check(root)?;
        Ok(result)
    }
    fn document(&self) -> Vec<u8> {
        json!({"project":self.project,"revision":self.revision})
            .to_string()
            .into_bytes()
    }
    fn import(root: &Path, doc: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Saved {
            project: Project,
            revision: String,
        }
        if doc.len() > MAX_DOC {
            return Err("法术清单超过 2 MiB".into());
        }
        let saved: Saved = serde_json::from_slice(doc).map_err(|_| "法术清单格式无效")?;
        if saved.project.format != FORMAT {
            return Err("法术清单版本不符".into());
        }
        let out = Self::build(root, saved.project.changes.clone())?;
        if saved.revision != out.revision || saved.project != out.project {
            return Err("清单与原文件或重算结果不符".into());
        }
        Ok(out)
    }
    fn check(&self, root: &Path) -> Result<()> {
        let mut left = MAX_INPUT;
        for f in &self.project.files {
            let raw = read(root, Path::new(&f.file), left)?;
            left -= raw.len();
            if digest(&raw) != f.original {
                return Err(format!("{} 在核对期间发生变化", f.file));
            }
        }
        Ok(())
    }
    fn summary(&self) -> Value {
        json!({"ok":true,"read_only":true,"verified_rollback":true,"revision":self.revision,
            "fields":self.project.changes.len(),"files":self.project.files.len(),
            "entries":self.project.changes.iter().map(|c|(&c.file,c.index)).collect::<BTreeSet<_>>().len(),
            "bytes":self.outputs.values().map(Vec::len).sum::<usize>()})
    }
    fn publish(&self, root: &Path, dest: &Path, mut excluded: Vec<PathBuf>) -> Result<Value> {
        excluded.push(root.to_owned());
        let stage = copy_output::stage(&excluded, dest, ".magic-")?;
        for (relative, bytes) in &self.outputs {
            let path = stage.path().join(relative);
            fs::create_dir_all(path.parent().ok_or("目录不完整")?).map_err(|e| e.to_string())?;
            copy_output::verified_file(&path, bytes)?;
        }
        copy_output::verified_file(&stage.path().join(MANIFEST), &self.document())?;
        let mut result = verify(root, stage.path(), &self.revision)?;
        let folder = copy_output::finish(stage, dest, "magic-copy")?;
        result["folder"] = json!(folder);
        result["project_path"] = json!(folder.join(MANIFEST));
        Ok(result)
    }
}

pub(crate) fn for_bundle(root: &Path, raw: &str) -> Result<crate::xml_bundle::Part> {
    let p = Preview::import(root, raw.as_bytes())?;
    Ok(crate::xml_bundle::Part {
        document: json!({"project":p.project,"revision":p.revision}),
        outputs: p.outputs,
    })
}

fn verify(root: &Path, folder: &Path, revision: &str) -> Result<Value> {
    plain(folder, true)?;
    let manifest = || copy_output::read_limited(folder, Path::new(MANIFEST), MAX_DOC);
    let raw = manifest()?;
    let p = Preview::import(root, &raw)?;
    if p.revision != revision {
        return Err("所选目录与本次法术预览不一致".into());
    }
    let tree = || copy_output::check_tree(folder, MANIFEST, p.outputs.keys());
    tree()?;
    for (path, bytes) in &p.outputs {
        if copy_output::read_limited(folder, path, bytes.len())? != *bytes {
            return Err(format!("法术副本内容不符 · {}", path.display()));
        }
    }
    p.check(root)?;
    tree()?;
    if raw != manifest()? {
        return Err("核对期间清单已变化".into());
    }
    Ok(p.summary())
}

#[tauri::command(async)]
pub(crate) fn get_magic_copy_catalog() -> Value {
    reply(using_root(catalog))
}

#[tauri::command(async)]
pub(crate) fn preview_magic_copy(changes: Option<Vec<Change>>, document: Option<String>) -> Value {
    reply(using_root(|root| {
        let p = match (changes, document) {
            (Some(items), None) => Preview::build(root, items)?,
            (None, Some(doc)) => Preview::import(root, doc.as_bytes())?,
            _ => return Err("请选择法术参数或导入清单".into()),
        };
        let mut result = p.summary();
        result["document"] = json!({"project":p.project,"revision":p.revision});
        Ok(result)
    }))
}

#[tauri::command(async)]
pub(crate) fn export_magic_copy(document: String) -> Value {
    reply(using_root(|root| {
        let p = Preview::import(root, document.as_bytes())?;
        let mut excluded = crate::save_roots();
        excluded.extend(crate::save_backup_root());
        p.publish(root, &reports::output_dir(FOLDER)?, excluded)
    }))
}

#[tauri::command]
pub(crate) async fn verify_magic_copy(window: tauri::Window, revision: String) -> Value {
    #[cfg(windows)]
    {
        let owner = match window.hwnd() {
            Ok(h) => h.0 as usize,
            Err(e) => return reply(Err(e.to_string())),
        };
        let result = tauri::async_runtime::spawn_blocking(move || {
            let Some(folder) =
                copy_output::pick(owner, FOLDER, "选择包含 magic-project.json 的法术副本目录")?
            else {
                return Ok(json!({"ok":false,"read_only":true,"cancelled":true}));
            };
            using_root(|root| verify(root, &folder, &revision))
        })
        .await;
        reply(result.unwrap_or_else(|e| Err(e.to_string())))
    }
    #[cfg(not(windows))]
    {
        let _ = (window, revision);
        reply(Err("此平台尚不支持目录选择".into()))
    }
}
