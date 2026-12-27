//! Compose reviewed recipe, shop, spell, event, rate and wave projects. Relative paths
//! come from the Rust catalogs. An export never doubles as an installation.
use crate::{
    copy_output, magic_copy,
    pandora_queue::copy as pandora,
    rate_copy,
    recipe_files::copy as recipe,
    reports,
    save_snapshots::{digest, plain},
    shop_copy,
    wave_catalog::copy as wave,
    xml_copy::{self, reply, using_root},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) use tests::retained_shop;

type Result<T> = std::result::Result<T, String>;
const FORMAT: &str = "ctw-xml-project/1";
const MANIFEST: &str = "xml-project.json";
const FOLDER: &str = "xml_projects";
const RECOVERY: &str = "xml-recovery.json";
const DOC_LIMIT: usize = 2 * 1024 * 1024;
const MAX_DOCUMENTS: usize = 6;
const MAX_MANIFEST: usize = (MAX_DOCUMENTS + 1) * DOC_LIMIT + 1024;
const MAX_SOURCE: usize = 48 * 1024 * 1024;

pub(crate) struct Part {
    pub document: Value,
    pub outputs: BTreeMap<PathBuf, Vec<u8>>,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: String,
    documents: Vec<Value>,
    // Older folders only had the combined manifest. New folders also
    // contain one independently importable plan for each editor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    plans: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    merged: BTreeMap<String, String>,
    revision: String,
}

struct File {
    original: String,
    updated: Vec<u8>,
}

struct Bundle {
    manifest: Manifest,
    files: BTreeMap<PathBuf, File>,
}

#[derive(Clone, Copy)]
enum Origin {
    Installed,
    Archive,
}

impl Manifest {
    fn plan_names(documents: &[Value]) -> Result<Vec<String>> {
        documents
            .iter()
            .map(|d| {
                let name = match d["project"]["format"].as_str() {
                    Some(recipe::FORMAT) => "recipe",
                    Some(shop_copy::FORMAT) => "shop",
                    Some(magic_copy::FORMAT) => "magic",
                    Some(pandora::FORMAT) => "pandora",
                    Some(rate_copy::FORMAT) => "rate",
                    Some(wave::FORMAT) => "wave",
                    _ => return Err("单类清单类型不符".into()),
                };
                Ok(format!("plans/{name}-project.json"))
            })
            .collect()
    }

    fn plan_files(&self) -> impl Iterator<Item = (&Path, &Value)> {
        self.plans.iter().map(Path::new).zip(&self.documents)
    }

    // Validate the complete tree before the catalog readers enumerate data/
    // and mods/. Never descend into a link or accept absolute/aliased paths.
    fn preflight(&self, folder: &Path) -> Result<()> {
        if !self.plans.is_empty() && self.plans != Self::plan_names(&self.documents)? {
            return Err("单类清单文件与类别不一致".into());
        }
        let mut paths: Vec<_> = self.plans.iter().map(PathBuf::from).collect();
        let mut names = BTreeSet::new();
        for document in &self.documents {
            let records = document["project"]["files"]
                .as_array()
                .ok_or("整合清单缺少文件")?;
            let limit = if document["project"]["format"] == rate_copy::FORMAT {
                rate_copy::MAX_ROWS
            } else {
                4096
            };
            if records.is_empty() || records.len() > limit {
                return Err("整合清单文件数量无效".into());
            }
            for record in records {
                let name = record["file"].as_str().ok_or("整合清单缺少文件名")?;
                if name.len() > 768
                    || name.contains(['\\', ':', '\0'])
                    || name
                        .split('/')
                        .any(|p| p.is_empty() || p.ends_with(['.', ' ']))
                    || !name.to_ascii_lowercase().ends_with(".xml")
                    || !(name.starts_with("data/") || name.starts_with("mods/"))
                {
                    return Err("整合清单文件路径无效".into());
                }
                if !names.insert(name.to_lowercase()) {
                    if document["project"]["format"] != rate_copy::FORMAT
                        || !self.merged.contains_key(name)
                    {
                        return Err("整合清单文件重复".into());
                    }
                    continue;
                }
                paths.extend(["original", "modified"].map(|dir| Path::new(dir).join(name)));
            }
        }
        copy_output::check_tree(folder, MANIFEST, &paths)
    }
}

impl Bundle {
    fn build(root: &Path, documents: Vec<String>) -> Result<Self> {
        Self::compose(root, documents, Origin::Installed)
    }

    fn compose(root: &Path, documents: Vec<String>, origin: Origin) -> Result<Self> {
        if !(1..=MAX_DOCUMENTS).contains(&documents.len()) {
            return Err(format!("请选 1 到 {MAX_DOCUMENTS} 份清单，每类最多一份"));
        }
        let mut parts = BTreeMap::new();
        for raw in documents {
            if raw.len() > DOC_LIMIT {
                return Err("单份 XML 清单不能超过 2 MiB".into());
            }
            // Dispatch only. Each editor then decodes the original input with
            // its strict schema and rebuilds every change from the local files.
            let header: Value = serde_json::from_str(&raw).map_err(|_| "清单不是有效的 JSON")?;
            let (order, name, import): (u8, _, fn(&Path, &str) -> Result<Part>) =
                match header["project"]["format"].as_str() {
                    Some(recipe::FORMAT) => (
                        0,
                        "配方",
                        match origin {
                            Origin::Installed => recipe::for_bundle,
                            Origin::Archive => recipe::replay_retained,
                        },
                    ),
                    Some(shop_copy::FORMAT) => (1, "商店", shop_copy::for_bundle),
                    Some(magic_copy::FORMAT) => (2, "法术", magic_copy::for_bundle),
                    Some(pandora::FORMAT) => (3, "潘多拉", pandora::for_bundle),
                    Some(rate_copy::FORMAT) => (4, "倍率", rate_copy::for_bundle),
                    Some(wave::FORMAT) => (5, "红门波次", wave::for_bundle),
                    _ => {
                        return Err(
                            "请导入配方、商店、法术、潘多拉、倍率或红门波次单类清单，整合目录请用“打开目录”"
                                .into(),
                        )
                    }
                };
            if parts.contains_key(&order) {
                return Err(format!("{name}清单重复，请先合并同类变更"));
            }
            let part = import(root, &raw).map_err(|e| format!("{name} · {e}"))?;
            parts.insert(order, part);
        }
        let mut files = BTreeMap::<PathBuf, File>::new();
        let mut owners = BTreeMap::new();
        let mut merged = BTreeMap::new();
        let mut documents = Vec::new();
        for mut part in parts.into_values() {
            let format = part.document["project"]["format"]
                .as_str()
                .ok_or("缺少项目类型")?;
            let records = part.document["project"]["files"]
                .as_array()
                .ok_or("清单缺少文件")?;
            if records.is_empty() || records.len() != part.outputs.len() {
                return Err("清单和文件数量不一致".into());
            }
            for record in records {
                let name = record["file"].as_str().ok_or("文件名缺失")?;
                let (path, updated) = part
                    .outputs
                    .remove_entry(Path::new(name))
                    .ok_or("清单与来源目录不符")?;
                if !path.components().all(|v| matches!(v, Component::Normal(_)))
                    || record["copy"] != digest(&updated)
                    || record["original"] == record["copy"]
                {
                    return Err(format!("文件重复、路径或副本摘要异常 · {name}"));
                }
                let original = record["original"]
                    .as_str()
                    .ok_or("缺少原件摘要")?
                    .to_owned();
                let key = name.replace('\\', "/").to_lowercase();
                if let Some(previous) = owners.insert(key, format.to_string()) {
                    let file = files.get_mut(&path).ok_or("同一文件名的大小写不一致")?;
                    if format != rate_copy::FORMAT || original != file.original {
                        return Err(format!("整合项目的来源不一致 · {name}"));
                    }
                    file.updated =
                        rate_copy::overlay(&part.document, name, &file.updated, &previous)
                            .map_err(|e| format!("无法合并倍率 · {name} · {e}"))?;
                    merged.insert(name.to_string(), digest(&file.updated));
                } else {
                    files.insert(path, File { original, updated });
                }
            }
            documents.push(part.document);
        }
        let revisions: Vec<_> = documents.iter().map(|d| &d["revision"]).collect();
        let signature = if merged.is_empty() {
            json!([FORMAT, revisions])
        } else {
            json!([FORMAT, revisions, merged])
        };
        let revision = digest(signature.to_string().as_bytes());
        let manifest = Manifest {
            format: FORMAT.into(),
            plans: Manifest::plan_names(&documents)?,
            documents,
            merged,
            revision,
        };
        Ok(Self { manifest, files })
    }

    fn expect_revision(&self, expected: &str) -> Result<()> {
        if self.manifest.revision != expected {
            return Err("整合清单与当前核对结果不一致".into());
        }
        Ok(())
    }

    fn summary(&self) -> Value {
        json!({"ok":true,"read_only":true,"revision":self.manifest.revision,
            "documents":self.manifest.documents,"files":self.files.len(),"merged":self.manifest.merged,
            "bytes":self.files.values().map(|f|f.updated.len()).sum::<usize>()})
    }

    fn original(root: &Path, path: &Path, file: &File) -> Result<Vec<u8>> {
        let data = xml_copy::read(root, path, MAX_SOURCE)?;
        if digest(&data) != file.original {
            return Err(format!("来源文件已变化 · {}", path.display()));
        }
        Ok(data)
    }

    fn recheck(&self, root: &Path) -> Result<()> {
        for (path, file) in &self.files {
            Self::original(root, path, file)?;
        }
        Ok(())
    }

    fn check_folder(&self, root: &Path, folder: &Path) -> Result<()> {
        let paths: Vec<_> = self
            .files
            .keys()
            .flat_map(|path| ["original", "modified"].map(|dir| Path::new(dir).join(path)))
            .chain(self.manifest.plans.iter().map(PathBuf::from))
            .collect();
        let tree = || copy_output::check_tree(folder, MANIFEST, &paths);
        tree()?;
        for (path, document) in self.manifest.plan_files() {
            if copy_output::read_limited(folder, path, DOC_LIMIT)?
                != document.to_string().as_bytes()
            {
                return Err(format!("单类清单与整合项目不一致 · {}", path.display()));
            }
        }
        for (path, file) in &self.files {
            let original = Self::original(root, path, file)?;
            for (dir, expected) in [("original", &original), ("modified", &file.updated)] {
                let key = Path::new(dir).join(path);
                if copy_output::read_limited(folder, &key, expected.len())? != *expected {
                    return Err(format!("文件内容不符 · {}", key.display()));
                }
            }
        }
        tree()?;
        let raw = copy_output::read_limited(folder, Path::new(MANIFEST), MAX_MANIFEST)?;
        if raw != serde_json::to_vec(&self.manifest).map_err(|e| e.to_string())? {
            return Err("整合清单内容已变化".into());
        }
        Ok(())
    }

    fn open(folder: &Path, expected: Option<&str>) -> Result<Self> {
        plain(folder, true)?;
        let raw = copy_output::read_limited(folder, Path::new(MANIFEST), MAX_MANIFEST)?;
        let saved: Manifest = serde_json::from_slice(&raw).map_err(|_| "整合清单格式无效")?;
        if saved.format != FORMAT || !(1..=MAX_DOCUMENTS).contains(&saved.documents.len()) {
            return Err("整合清单版本或数量不符".into());
        }
        saved.preflight(folder)?;
        let originals = folder.join("original");
        let mut data = Self::compose(
            &originals,
            saved.documents.iter().map(Value::to_string).collect(),
            Origin::Archive,
        )?;
        if saved.plans.is_empty() {
            data.manifest.plans.clear();
        }
        data.expect_revision(&saved.revision)?;
        if let Some(revision) = expected {
            data.expect_revision(revision)?;
        }
        data.check_folder(&originals, folder)?;
        Ok(data)
    }

    fn comparison(&self, root: Option<&Path>) -> &'static str {
        let Some(root) = root else {
            return "unavailable";
        };
        let mut state = "matching";
        for (path, file) in &self.files {
            match xml_copy::read(root, path, MAX_SOURCE) {
                Ok(bytes) if digest(&bytes) != file.original => return "different",
                Err(_) => state = "unavailable",
                _ => {}
            }
        }
        state
    }

    fn publish(&self, root: &Path, dest: &Path, excluded: &[PathBuf]) -> Result<Value> {
        let temp = copy_output::stage(excluded, dest, ".xml-")?;
        for (path, file) in &self.files {
            let original = Self::original(root, path, file)?;
            write(&temp.path().join("original").join(path), &original)?;
            write(&temp.path().join("modified").join(path), &file.updated)?;
        }
        for (path, document) in self.manifest.plan_files() {
            write(&temp.path().join(path), document.to_string().as_bytes())?;
        }
        let raw = serde_json::to_vec(&self.manifest).map_err(|e| e.to_string())?;
        copy_output::verified_file(&temp.path().join(MANIFEST), &raw)?;
        self.check_folder(root, temp.path())?;
        let folder = copy_output::finish(temp, dest, "xml-project")?;
        Ok(self.location(&folder))
    }

    fn location(&self, folder: &Path) -> Value {
        let mut result = self.summary();
        result["folder"] = json!(folder);
        result["project_path"] = json!(folder.join(MANIFEST));
        result["plans"] = json!(self.manifest.plans);
        result["verified_originals"] = json!(true);
        result
    }

    // Read the retained originals, never a user-provided path or XML payload.
    fn recover(&self, folder: &Path, dest: &Path, excluded: &[PathBuf]) -> Result<Value> {
        let temp = copy_output::stage(excluded, dest, ".xml-recovery-")?;
        let mut files = Vec::new();
        for (path, file) in &self.files {
            let original = xml_copy::read(&folder.join("original"), path, MAX_SOURCE)?;
            if digest(&original) != file.original {
                return Err(format!("留存原件已变化 · {}", path.display()));
            }
            write(&temp.path().join(path), &original)?;
            files.push(json!({"file":path,"sha256":file.original}));
        }
        let record =
            json!({"format":"ctw-xml-recovery/1","revision":self.manifest.revision,"files":files});
        copy_output::verified_file(&temp.path().join(RECOVERY), record.to_string().as_bytes())?;
        copy_output::check_tree(temp.path(), RECOVERY, self.files.keys())?;
        self.check_folder(&folder.join("original"), folder)?;
        let restored = copy_output::finish(temp, dest, "xml-recovery")?;
        let mut result = self.location(folder);
        result["recovery_path"] = json!(restored);
        Ok(result)
    }
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().ok_or("目录不完整")?).map_err(|e| e.to_string())?;
    copy_output::verified_file(path, bytes)
}

fn excluded(root: Option<&Path>) -> Vec<PathBuf> {
    let mut roots = crate::save_roots();
    roots.extend(crate::save_backup_root());
    roots.extend(root.map(Path::to_path_buf));
    roots.extend(crate::local_data::runtime_root());
    roots
}

#[tauri::command(async)]
pub(crate) fn preview_xml_bundle(documents: Vec<String>) -> Value {
    reply(using_root(|root| {
        let bundle = Bundle::build(root, documents)?;
        bundle.recheck(root)?;
        Ok(bundle.summary())
    }))
}

#[tauri::command(async)]
pub(crate) fn export_xml_bundle(documents: Vec<String>, revision: String) -> Value {
    reply(using_root(|root| {
        let bundle = Bundle::build(root, documents)?;
        bundle.expect_revision(&revision)?;
        bundle.publish(root, &reports::output_dir(FOLDER)?, &excluded(Some(root)))
    }))
}

#[tauri::command]
pub(crate) async fn open_xml_bundle(
    window: tauri::Window,
    revision: Option<String>,
    recover: bool,
) -> Value {
    #[cfg(windows)]
    {
        if recover && revision.is_none() {
            return reply(Err("请先打开并核对需要恢复的整合目录".into()));
        }
        let owner = match window.hwnd() {
            Ok(h) => h.0 as usize,
            Err(e) => return reply(Err(e.to_string())),
        };
        let result = tauri::async_runtime::spawn_blocking(move || {
            let Some(folder) =
                copy_output::pick(owner, FOLDER, "选择包含 xml-project.json 的整合目录")?
            else {
                return Ok(json!({"ok":false,"read_only":true,"cancelled":true}));
            };
            let bundle = Bundle::open(&folder, revision.as_deref())?;
            let root = crate::local_data::file_root();
            let mut response = if recover {
                let mut roots = excluded(root.as_deref());
                roots.push(folder.clone());
                bundle.recover(&folder, &reports::output_dir("xml_recoveries")?, &roots)?
            } else {
                bundle.location(&folder)
            };
            response["source_state"] = json!(bundle.comparison(root.as_deref()));
            Ok(response)
        })
        .await;
        reply(result.unwrap_or_else(|e| Err(e.to_string())))
    }
    #[cfg(not(windows))]
    {
        let _ = (window, revision, recover);
        reply(Err("此平台尚不支持目录选择".into()))
    }
}
