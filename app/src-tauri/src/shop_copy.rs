//! Optional resource XML copies. Reports and changes are keyed by exact
//! source, ordinal, resource ID and content digest. Never write game files.
use crate::{
    copy_output, reports,
    save_snapshots::{digest, plain},
    xml_copy::{read, reply, using_root},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

#[cfg(test)]
pub(crate) mod budget;
#[cfg(test)]
mod tests;
mod xml;
type Result<T> = std::result::Result<T, String>;
pub(crate) const FORMAT: &str = "ctw-shop-copy/1";
const MANIFEST: &str = "shop-project.json";
const FOLDER: &str = "shop_copies";
const MAX_PRICE: u32 = 100_000_000;
const MAX_PACK: u32 = 1_000_000;
const MAX_SOURCE: usize = 48 * 1024 * 1024;
const MAX_DOC: usize = 2 * 1024 * 1024;

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Quote {
    price: Option<u32>,
    pack: Option<u32>,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    file: String,
    index: usize,
    id: String,
    file_revision: String,
    before: Quote,
    after: Quote,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Entry {
    file: String,
    original: String,
    copy: String,
    total: usize,
    edited: usize,
}
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Project {
    format: String,
    changes: Vec<Change>,
    files: Vec<Entry>,
    fields: usize,
}
#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Document {
    revision: String,
    project: Project,
}
struct Source {
    relative: PathBuf,
    original: Vec<u8>,
    entries: Vec<xml::Row>,
    hash: String,
}
struct Output {
    source: Source,
    updated: Vec<u8>,
}
struct Preview {
    document: Document,
    outputs: Vec<Output>,
}

fn files(root: &Path) -> Result<BTreeMap<String, PathBuf>> {
    crate::xml_copy::files(root, "craft_resources")
}
impl Source {
    fn load(root: &Path, relative: PathBuf, remaining: &mut usize) -> Result<Self> {
        let original = read(root, &relative, *remaining)?;
        *remaining -= original.len();
        let entries = xml::rows(&original).map_err(|e| format!("{} · {e}", relative.display()))?;
        let hash = digest(&original);
        Ok(Self {
            relative,
            original,
            entries,
            hash,
        })
    }
}
fn catalog(root: &Path) -> Result<Value> {
    let paths = files(root)?;
    let mut remaining = MAX_SOURCE;
    let mut rows = vec![];
    let mut counts = BTreeMap::new();
    let names = crate::item_display_names_in(Some(root), &crate::read_config());
    let mut skipped = Vec::new();
    for (file, relative) in &paths {
        let source = match Source::load(root, relative.clone(), &mut remaining) {
            Ok(source) => source,
            Err(_) => {
                skipped.push(file.clone());
                continue;
            }
        };
        for (index, r) in source.entries.iter().enumerate() {
            let key = r.id.to_ascii_lowercase();
            let title = names
                .get(&key)
                .unwrap_or(&r.id);
            *counts.entry(key).or_insert(0usize) += 1;
            rows.push(
                json!({"id":r.id,"name":title,"index":index,"file":file,"file_revision":source.hash,
                "no_shop":r.no_shop,"before":r.quote}),
            );
        }
    }
    if rows.is_empty() && !skipped.is_empty() {
        return Err(format!("未读到可核对的商品，请检查 {}", skipped[0]));
    }
    Ok(
        json!({"ok":true,"read_only":true,"files":paths.len()-skipped.len(),
        "skipped_files":skipped,"rows":rows,"total":rows.len(),
        "unique":counts.len(),"duplicates":counts.values().filter(|&&n|n>1).count()}),
    )
}
impl Preview {
    fn build(root: &Path, mut changes: Vec<Change>) -> Result<Self> {
        if changes.is_empty() || changes.len() > 4096 {
            return Err("请选择 1 至 4096 个资源条目".into());
        }
        changes.sort_by(|a, b| (&a.file, a.index).cmp(&(&b.file, b.index)));
        let mut paths = files(root)?;
        let mut groups = BTreeMap::<&String, Vec<&Change>>::new();
        for c in &changes {
            if c.id.len() > 512 || c.file.len() > 768 || c.file_revision.len() != 64 {
                return Err("清单内的资源条目无效".into());
            }
            groups.entry(&c.file).or_default().push(c);
        }
        let mut remaining = MAX_SOURCE;
        let mut outputs = vec![];
        let mut entries = vec![];
        for (file, items) in groups {
            let relative = paths
                .remove(file)
                .ok_or("所选资源文件已不存在，请重新打开目录")?;
            let source = Source::load(root, relative, &mut remaining)?;
            if items.iter().any(|c| c.file_revision != source.hash) {
                return Err(format!("{file} 来源已更新，请重新打开目录"));
            }
            let updated = xml::rewrite(&source.original, &source.entries, &items)?;
            entries.push(Entry {
                file: file.clone(),
                original: source.hash.clone(),
                copy: digest(&updated),
                total: source.entries.len(),
                edited: items.len(),
            });
            outputs.push(Output { source, updated });
        }
        let fields = changes
            .iter()
            .map(|c| {
                usize::from(c.before.price != c.after.price)
                    + usize::from(c.before.pack != c.after.pack)
            })
            .sum();
        let project = Project {
            format: FORMAT.into(),
            changes,
            files: entries,
            fields,
        };
        let revision = digest(&serde_json::to_vec(&project).map_err(|e| e.to_string())?);
        let document = Document { project, revision };
        if serde_json::to_vec(&document)
            .map_err(|e| e.to_string())?
            .len()
            > MAX_DOC
        {
            return Err("商店清单超过 2 MiB".into());
        }
        Ok(Self { document, outputs })
    }
    fn import(root: &Path, raw: &str) -> Result<Self> {
        if raw.len() > MAX_DOC {
            return Err("商店清单超过 2 MiB".into());
        }
        let saved: Document = serde_json::from_str(raw).map_err(|_| "商店清单的格式无效")?;
        if saved.project.format != FORMAT {
            return Err("不支持此版本的商店清单".into());
        }
        let data = Self::build(root, saved.project.changes.clone())?;
        if data.document != saved {
            return Err("清单与当前资源或重算结果不符".into());
        }
        Ok(data)
    }
    fn recheck(&self, root: &Path) -> Result<()> {
        for output in &self.outputs {
            let s = &output.source;
            if read(root, &s.relative, s.original.len())? != s.original {
                return Err("资源文件已变化，请重新核对".into());
            }
        }
        Ok(())
    }
    fn summary(&self) -> Value {
        let p = &self.document.project;
        json!({"ok":true,"read_only":true,"verified_rollback":true,"revision":self.document.revision,
            "entries":p.changes.len(),"fields":p.fields,"files":p.files.len(),
            "unchanged":p.files.iter().map(|f|f.total-f.edited).sum::<usize>(),
            "bytes":self.outputs.iter().map(|o|o.updated.len()).sum::<usize>()})
    }
    fn publish(
        &self,
        root: &Path,
        expected: &str,
        dest: &Path,
        mut excluded: Vec<PathBuf>,
    ) -> Result<Value> {
        if self.document.revision != expected {
            return Err("当前商店清单和预览不一致".into());
        }
        excluded.push(root.to_owned());
        self.recheck(root)?;
        let temp = copy_output::stage(&excluded, dest, ".shop-")?;
        for item in &self.outputs {
            let path = temp.path().join(&item.source.relative);
            fs::create_dir_all(path.parent().ok_or("资源目录异常")?).map_err(|e| e.to_string())?;
            copy_output::verified_file(&path, &item.updated)?;
        }
        let raw = serde_json::to_vec(&self.document).map_err(|e| e.to_string())?;
        copy_output::verified_file(&temp.path().join(MANIFEST), &raw)?;
        let mut response = verify(root, temp.path(), expected)?;
        let folder = copy_output::finish(temp, dest, "shop-copy")?;
        response["folder"] = json!(folder);
        response["project_path"] = json!(folder.join(MANIFEST));
        Ok(response)
    }
}
pub(crate) fn for_bundle(root: &Path, raw: &str) -> Result<crate::xml_bundle::Part> {
    let p = Preview::import(root, raw)?;
    Ok(crate::xml_bundle::Part {
        document: json!(p.document),
        outputs: p
            .outputs
            .into_iter()
            .map(|f| (f.source.relative, f.updated))
            .collect(),
    })
}

fn verify(root: &Path, folder: &Path, expected: &str) -> Result<Value> {
    plain(folder, true)?;
    let manifest = || copy_output::read_limited(folder, Path::new(MANIFEST), MAX_DOC);
    let raw = manifest()?;
    let preview = Preview::import(
        root,
        std::str::from_utf8(&raw).map_err(|_| "清单不是有效 UTF-8")?,
    )?;
    if preview.document.revision != expected {
        return Err("所选目录与当前预览不是同一份清单".into());
    }
    let tree = || {
        copy_output::check_tree(
            folder,
            MANIFEST,
            preview.outputs.iter().map(|o| &o.source.relative),
        )
    };
    tree()?;
    for item in &preview.outputs {
        let name = &item.source.relative;
        if copy_output::read_limited(folder, name, item.updated.len())? != item.updated {
            return Err(format!("副本内容不符 · {}", name.display()));
        }
    }
    preview.recheck(root)?;
    tree()?;
    if manifest()? != raw {
        return Err("核对期间清单已变化".into());
    }
    Ok(preview.summary())
}

#[tauri::command(async)]
pub(crate) fn get_shop_copy_catalog() -> Value {
    reply(using_root(catalog))
}
#[tauri::command(async)]
pub(crate) fn preview_shop_copy(changes: Option<Vec<Change>>, document: Option<String>) -> Value {
    reply(using_root(|root| {
        let preview = match (changes, document) {
            (Some(v), None) => Preview::build(root, v)?,
            (None, Some(v)) => Preview::import(root, &v)?,
            _ => return Err("请选择清单或商店变更".into()),
        };
        preview.recheck(root)?;
        let mut out = preview.summary();
        out["document"] = json!(preview.document);
        Ok(out)
    }))
}
#[tauri::command(async)]
pub(crate) fn export_shop_copy(changes: Vec<Change>, revision: String) -> Value {
    reply(using_root(|root| {
        let preview = Preview::build(root, changes)?;
        let dest = reports::output_dir(FOLDER)?;
        let mut excluded = crate::save_roots();
        excluded.extend(crate::save_backup_root());
        preview.publish(root, &revision, &dest, excluded)
    }))
}
#[tauri::command]
pub(crate) async fn verify_shop_copy(window: tauri::Window, revision: String) -> Value {
    #[cfg(windows)]
    {
        let owner = match window.hwnd() {
            Ok(h) => h.0 as usize,
            Err(e) => return reply(Err(e.to_string())),
        };
        let result = tauri::async_runtime::spawn_blocking(move || {
            let Some(folder) =
                copy_output::pick(owner, FOLDER, "选择包含 shop-project.json 的资源副本目录")?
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
