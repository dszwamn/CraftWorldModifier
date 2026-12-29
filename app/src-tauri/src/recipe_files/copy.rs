//! Multi-recipe XML projects. Paths are resolved from the current file catalog;
//! the receiver cannot select arbitrary paths or change installation files.
use super::{
    digest, grid_from_ingredients, ingredient_patch, ingredients_from_grid, nodes,
    parse_ingredients, parse_produce, source, text, valid_id, Result,
};
use crate::{
    copy_output, equipment_resources, local_data, recipe_files_in, reports, save_snapshots::plain,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub(crate) mod verify;

type Grid = [String; 9];
pub(crate) const FORMAT: &str = "ctw-recipe-copy/1";
const MAX_PROJECT: usize = 2 * 1024 * 1024;
const MAX_SOURCE: usize = 48 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    file: String,
    index: usize,
    id: String,
    file_revision: String,
    before: Grid,
    after: Grid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    before_output_count: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    output_count: Option<u32>,
}
impl Change {
    fn count(&self) -> usize {
        self.before
            .iter()
            .zip(&self.after)
            .filter(|(a, b)| a != b)
            .count()
            + usize::from(self.before_output_count != self.output_count)
    }
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Entry {
    file: String,
    original: String,
    copy: String,
    total: usize,
    edited: usize,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Project {
    format: String,
    changes: Vec<Change>,
    files: Vec<Entry>,
    changed_cells: usize,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Document {
    project: Project,
    revision: String,
}
struct Source {
    path: PathBuf,
    relative: PathBuf,
    original: Vec<u8>,
    updated: Vec<u8>,
}
struct Preview {
    doc: Document,
    sources: Vec<Source>,
}

pub(super) fn material_ids(root: &Path) -> BTreeSet<String> {
    use quick_xml::{events::Event, Reader, XmlVersion};
    let mut ids = BTreeSet::new();
    for path in equipment_resources::resource_files(root) {
        let Ok(raw) = fs::read_to_string(path) else {
            continue;
        };
        let mut reader = Reader::from_str(raw.trim_start_matches('\u{feff}'));
        reader.config_mut().check_end_names = false;
        loop {
            let tag = match reader.read_event() {
                Ok(Event::Start(t) | Event::Empty(t)) if t.name().as_ref() == "resource" => t,
                Ok(Event::Eof) | Err(_) => break,
                _ => continue,
            };
            if let Ok(Some(attr)) = tag.try_get_attribute("name") {
                if let Ok(id) = attr.normalized_value(XmlVersion::Implicit1_0) {
                    let id = id.trim();
                    if valid_id(id) {
                        ids.insert(id.to_owned());
                    }
                }
            }
        }
    }
    ids
}

fn read_original(root: &Path, path: &Path) -> Result<Vec<u8>> {
    plain(path, false)?;
    let actual = path.canonicalize().map_err(|e| e.to_string())?;
    if !actual.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
        return Err("配方来源不在所选目录内".into());
    }
    let size = fs::metadata(path).map_err(|e| e.to_string())?.len();
    if size > MAX_SOURCE as u64 {
        return Err("配方文件过大".into());
    }
    fs::read(path).map_err(|e| e.to_string())
}

fn rewrite(
    original: &[u8],
    updates: &[&Change],
    known: Option<&BTreeSet<String>>,
) -> Result<(Vec<u8>, usize)> {
    let xml = text(original)?;
    let (_, view) = crate::xml_copy::view(xml.as_bytes())?;
    let doc = roxmltree::Document::parse(&view).map_err(|e| e.to_string())?;
    let rows = nodes(&doc).collect::<Vec<_>>();
    let mut patches = Vec::new();
    let mut seen = BTreeSet::new();
    for u in updates {
        let n = rows.get(u.index).ok_or("配方序号已变化")?;
        if !seen.insert(u.index)
            || n.attribute("name").map(str::trim) != Some(&u.id)
            || u.id.trim().is_empty()
            || parse_produce(n.attribute("produce").unwrap_or(""))
                .0
                .is_empty()
        {
            return Err("配方缺失、重复或与对应序号不符".into());
        }
        let raw = n.attribute("ingredients").unwrap_or("");
        let parts = parse_ingredients(raw);
        let mut cells = BTreeSet::new();
        if parts.len() != raw.split(',').filter(|p| !p.trim().is_empty()).count()
            || !parts
                .iter()
                .all(|(id, i)| valid_id(id) && (1..=9).contains(i) && cells.insert(i))
            || grid_from_ingredients(raw) != u.before
            || u.count() == 0
        {
            return Err("材料位置重复、原值不符或没有实际变化".into());
        }
        for (a, b) in u.before.iter().zip(&u.after) {
            if !b.is_empty()
                && (!valid_id(b) || a != b && known.is_some_and(|ids| !ids.contains(b)))
            {
                return Err(format!("材料未在当前资源目录中确认：{b}"));
            }
        }
        if u.before != u.after {
            let payload = ingredients_from_grid(&u.after);
            patches.push(ingredient_patch(xml, n.range(), &payload)?);
        }
        match (u.before_output_count, u.output_count) {
            (None, None) => {}
            (Some(old), Some(new))
                if old != new
                    && old > 0
                    && old <= ctw_game::recipes::MAX_OUTPUT_COUNT
                    && parse_produce(n.attribute("produce").unwrap_or("")).1 == old as i32 =>
            {
                patches.push(super::output_patch(xml, *n, new)?);
            }
            _ => return Err("副本的产出数量或原值不符".into()),
        }
    }
    // Splice each selected attribute once, preserving all untouched bytes,
    // including BOM, CRLF, comment contents and any other attributes.
    patches.sort_by_key(|p| p.0.start);
    let mut updated = String::with_capacity(xml.len());
    let mut cursor = 0;
    let mut inverse = Vec::new();
    for (range, replacement) in patches {
        if range.start < cursor {
            return Err("配方材料范围重叠".into());
        }
        updated.push_str(&xml[cursor..range.start]);
        let start = updated.len();
        updated.push_str(&replacement);
        inverse.push((start..updated.len(), &xml[range.clone()]));
        cursor = range.end;
    }
    updated.push_str(&xml[cursor..]);
    let (_, view_after) = crate::xml_copy::view(updated.as_bytes())?;
    let checked = roxmltree::Document::parse(&view_after).map_err(|e| e.to_string())?;
    let result = nodes(&checked).collect::<Vec<_>>();
    if rows.len() != result.len()
        || updates.iter().any(|u| {
            grid_from_ingredients(result[u.index].attribute("ingredients").unwrap_or("")) != u.after
                || u.output_count.is_some_and(|q| {
                    parse_produce(result[u.index].attribute("produce").unwrap_or("")).1 != q as i32
                })
                || result[u.index].attribute("name") != rows[u.index].attribute("name")
        })
    {
        return Err("配方副本条目或材料校验失败".into());
    }
    let mut bytes = original[..original.len() - xml.len()].to_vec();
    bytes.extend_from_slice(updated.as_bytes());
    for (range, before) in inverse.into_iter().rev() {
        updated.replace_range(range, before);
    }
    if xml != updated {
        return Err("配方副本无法逐字节还原".into());
    }
    Ok((bytes, rows.len()))
}

#[derive(Clone, Copy)]
enum Materials {
    Installed,
    // Archives retain the edited recipes but not the entire material library.
    // Only allow byte-for-byte replay here. New exports always use Installed.
    Retained,
}

impl Preview {
    fn build(root: &Path, changes: Vec<Change>) -> Result<Self> {
        Self::rebuild(root, changes, Materials::Installed)
    }
    fn rebuild(root: &Path, mut changes: Vec<Change>, materials: Materials) -> Result<Self> {
        if !(1..=128).contains(&changes.len()) {
            return Err("请选择 1 至 128 条有变化的配方".into());
        }
        changes.sort_by(|a, b| (&a.file, a.index).cmp(&(&b.file, b.index)));
        let mut files = BTreeMap::new();
        for path in recipe_files_in(root) {
            if files.insert(source(&path), path).is_some() {
                return Err("配方目录存在同名来源，无法定位".into());
            }
        }
        let mut groups = BTreeMap::<&str, Vec<&Change>>::new();
        for u in &changes {
            if u.file.len() > 768 || u.id.len() > 512 || !files.contains_key(&u.file) {
                return Err("找不到选定的配方来源，请刷新目录".into());
            }
            groups.entry(&u.file).or_default().push(u);
        }
        let known = match materials {
            Materials::Installed => Some(material_ids(root)),
            Materials::Retained => None,
        };
        let mut list = Vec::new();
        let mut sources = Vec::new();
        let mut total_size = 0;
        for (label, group) in groups {
            let path = &files[label];
            let relative = path
                .strip_prefix(root)
                .map_err(|_| "来源不在配方目录内")?
                .to_path_buf();
            if relative
                .components()
                .any(|s| !matches!(s, std::path::Component::Normal(_)))
            {
                return Err("配方来源不是有效的相对路径".into());
            }
            let original = read_original(root, path)?;
            total_size += original.len();
            if total_size > MAX_SOURCE {
                return Err("所选配方文件合计超过 48 MB".into());
            }
            let sha = digest(&original);
            if group.iter().any(|u| u.file_revision != sha) {
                return Err(format!("{label} 内容已变化，请重新加载配方"));
            }
            let (updated, total) = rewrite(&original, &group, known.as_ref())?;
            list.push(Entry {
                file: label.into(),
                original: sha,
                copy: digest(&updated),
                total,
                edited: group.len(),
            });
            sources.push(Source {
                path: path.clone(),
                relative,
                original,
                updated,
            });
        }
        let changed_cells = changes.iter().map(Change::count).sum();
        let project = Project {
            format: FORMAT.into(),
            changes,
            files: list,
            changed_cells,
        };
        let revision = digest(&serde_json::to_vec(&project).map_err(|e| e.to_string())?);
        let doc = Document { project, revision };
        if serde_json::to_vec(&doc).map_err(|e| e.to_string())?.len() > MAX_PROJECT {
            return Err("配方清单超过 2 MB".into());
        }
        let preview = Self { doc, sources };
        preview.recheck(root)?;
        Ok(preview)
    }
    fn recheck(&self, root: &Path) -> Result<()> {
        for s in &self.sources {
            if read_original(root, &s.path)? != s.original {
                return Err("配方原文件已变化，请重新核对".into());
            }
        }
        Ok(())
    }
    fn import(root: &Path, raw: &str) -> Result<Self> {
        Self::decode(root, raw, Materials::Installed)
    }
    fn decode(root: &Path, raw: &str, materials: Materials) -> Result<Self> {
        if raw.len() > MAX_PROJECT {
            return Err("配方清单超过 2 MB".into());
        }
        let doc: Document = serde_json::from_str(raw).map_err(|_| "配方清单格式不符")?;
        if doc.project.format != FORMAT {
            return Err("不支持此版本的配方清单".into());
        }
        let preview = Self::rebuild(root, doc.project.changes.clone(), materials)?;
        if doc != preview.doc {
            return Err("配方清单与本机文件或导出摘要不符".into());
        }
        Ok(preview)
    }
    fn review(&self) -> Value {
        json!({"ok":true,"read_only":true,"verified_rollback":true,
            "document":self.doc,"revision":self.doc.revision})
    }
    fn publish(
        &self,
        root: &Path,
        output: &Path,
        mut roots: Vec<PathBuf>,
        expected: &str,
    ) -> Result<Value> {
        if self.doc.revision != expected {
            return Err("配方与预览不一致，请重新核对".into());
        }
        roots.push(root.to_path_buf());
        self.recheck(root)?;
        let tmp = copy_output::stage(&roots, output, "recipes-")?;
        let mut paths = Vec::new();
        for s in &self.sources {
            let dest = tmp.path().join(&s.relative);
            fs::create_dir_all(dest.parent().ok_or("找不到副本目录")?)
                .map_err(|e| e.to_string())?;
            copy_output::verified_file(&dest, &s.updated)?;
            paths.push(s.relative.clone());
        }
        let plan = "recipe-project.json";
        let data = serde_json::to_vec(&self.doc).map_err(|e| e.to_string())?;
        copy_output::verified_file(&tmp.path().join(plan), &data)?;
        self.recheck(root)?;
        let folder = copy_output::finish(tmp, output, "recipe-copy")?;
        Ok(
            json!({"ok":true,"read_only":true,"verified_rollback":true,"revision":expected,
            "folder":folder,"project_path":folder.join(plan),"files":paths,
            "changed_cells":self.doc.project.changed_cells,"changed_recipes":self.doc.project.changes.len()}),
        )
    }
}
pub(crate) fn for_bundle(root: &Path, raw: &str) -> Result<crate::xml_bundle::Part> {
    bundle_part(Preview::import(root, raw)?)
}
pub(crate) fn replay_retained(root: &Path, raw: &str) -> Result<crate::xml_bundle::Part> {
    bundle_part(Preview::decode(root, raw, Materials::Retained)?)
}
fn bundle_part(p: Preview) -> Result<crate::xml_bundle::Part> {
    Ok(crate::xml_bundle::Part {
        document: json!(p.doc),
        outputs: p
            .sources
            .into_iter()
            .map(|f| (f.relative, f.updated))
            .collect(),
    })
}

fn reply(r: Result<Value>) -> Value {
    r.unwrap_or_else(|error| json!({"ok":false,"read_only":true,"error":error}))
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_recipe_copy(changes: Option<Vec<Change>>, document: Option<String>) -> Value {
    reply((|| {
        let root = local_data::file_root().ok_or("找不到游戏目录")?;
        let p = match (changes, document) {
            (Some(c), None) => Preview::build(&root, c)?,
            (None, Some(raw)) => Preview::import(&root, &raw)?,
            _ => return Err("请选择一份清单或九宫格变更".into()),
        };
        Ok(p.review())
    })())
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn export_recipe_copy(changes: Vec<Change>, revision: String) -> Value {
    reply((|| {
        let root = local_data::file_root().ok_or("找不到游戏目录")?;
        let _lock = super::SYNC.lock().map_err(|_| "配方保存锁异常")?;
        let p = Preview::build(&root, changes)?;
        if local_data::file_root().as_deref() != Some(&root) {
            return Err("配方目录已变化".into());
        }
        p.publish(
            &root,
            &reports::output_dir("recipe_copies")?,
            crate::save_roots(),
            &revision,
        )
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const XML:&str="\u{feff}<recipes>\r\n<!-- <recipe name='r' ingredients='iron-3'/> -->\r\n<recipe name='r' produce='obj' ingredients = 'wood-1, wood-7' data='higher > lower'/>\r\n<recipe name='r' produce='obj' />\n<recipe name='r' produce='obj' ingredients='iron-3'></recipe></recipes>";
    fn fixture() -> (tempfile::TempDir, PathBuf, Vec<Change>) {
        let temp = tempdir().unwrap();
        let root = temp.path().join("game");
        let data = root.join("data");
        let sub = root.join("mods/special/data");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&sub).unwrap();
        fs::write(data.join("craft_resources.xml"),"<items><!-- <resource name='fake'/> --><resource name='wood'/><resource name='iron'/></items>").unwrap();
        let mut changes = Vec::new();
        for folder in [sub, data] {
            let path = folder.join("recipes.xml");
            fs::write(&path, XML).unwrap();
            for i in [1, 0] {
                let original = if i == 0 { "wood-1,wood-7" } else { "" };
                changes.push(Change {
                    file: source(&path),
                    id: "r".into(),
                    file_revision: digest(XML.as_bytes()),
                    index: i,
                    before: grid_from_ingredients(original).try_into().unwrap(),
                    after: grid_from_ingredients("iron-2,wood-5").try_into().unwrap(),
                    output_count: None,
                    before_output_count: None,
                });
            }
        }
        (temp, root, changes)
    }
    #[test]
    fn quantity_only_project_round_trip_keeps_materials_and_old_project_schema() {
        let (_temp, root, changes) = fixture();
        let old = serde_json::to_value(&changes[0]).unwrap();
        assert!(old.get("output_count").is_none());
        let mut row = changes[1].clone();
        row.after = row.before.clone();
        row.before_output_count = Some(1);
        row.output_count = Some(7);
        let preview = Preview::build(&root, vec![row.clone()]).unwrap();
        assert_eq!(
            preview.sources[0].updated,
            XML.replacen("produce='obj'", "produce='obj=7'", 1)
                .as_bytes()
        );
        let text = serde_json::to_string(&preview.doc).unwrap();
        assert_eq!(Preview::import(&root, &text).unwrap().doc, preview.doc);
        row.before_output_count = Some(9);
        assert!(Preview::build(&root, vec![row.clone()]).is_err());
        row.before_output_count = Some(1);
        row.output_count = Some(0);
        assert!(Preview::build(&root, vec![row]).is_err());
    }

    #[test]
    fn retained_recipe_replays_without_the_rest_of_the_installed_catalog() {
        let (temp, root, changes) = fixture();
        let preview = Preview::build(&root, changes).unwrap();
        let doc = serde_json::to_string(&preview.doc).unwrap();
        let archive = temp.path().join("retained");
        for source in &preview.sources {
            let path = archive.join(&source.relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, &source.original).unwrap();
        }
        assert!(for_bundle(&archive, &doc).is_err());
        let replay = replay_retained(&archive, &doc).unwrap();
        assert_eq!(replay.document, json!(preview.doc));
        for source in preview.sources {
            assert_eq!(replay.outputs[&source.relative], source.updated);
        }
        assert!(replay_retained(&archive, &doc.replace("iron", "other")).is_err());
    }
    #[test]
    fn multi_source_same_names_and_missing_attributes_preserve_exact_unselected_bytes() {
        let (temp, root, mut changes) = fixture();
        let p = Preview::build(&root, changes.clone()).unwrap();
        assert_eq!(p.doc.project.files.len(), 2);
        assert_eq!(p.doc.project.changed_cells, 12);
        changes.reverse();
        assert_eq!(p.doc, Preview::build(&root, changes).unwrap().doc);
        let out = temp.path().join("out");
        let result = p.publish(&root, &out, vec![], &p.doc.revision).unwrap();
        let path = Path::new(result["folder"].as_str().unwrap());
        let xml = XML.replace("wood-1, wood-7", "iron-2,wood-5").replace(
            "produce='obj' />",
            "produce='obj'  ingredients=\"iron-2,wood-5\"/>",
        );
        for file in ["data/recipes.xml", "mods/special/data/recipes.xml"] {
            assert_eq!(fs::read_to_string(path.join(file)).unwrap(), xml);
            assert_eq!(fs::read_to_string(root.join(file)).unwrap(), XML);
        }
        let raw = fs::read_to_string(path.join("recipe-project.json")).unwrap();
        assert!(!raw.contains(&root.to_string_lossy().to_string()));
        assert_eq!(Preview::import(&root, &raw).unwrap().doc, p.doc);
        assert!(Preview::import(&root, &raw.replace(&p.doc.revision, "invalid")).is_err());
        assert!(Preview::import(&root, &raw.replace("iron", "wood")).is_err());
        assert!(Preview::import(&root, &raw.replace("ctw-recipe-copy/1", "wrong")).is_err());
    }
    #[test]
    fn local_material_catalog_and_projects_agree_on_hyphenated_ids() {
        let (temp, root, mut changes) = fixture();
        let ids = ["mushroom-pies", "Ent-mushroom_tree"];
        let mut row = changes.remove(0);
        row.after[0] = ids[0].into();
        row.after[8] = ids[1].into();
        assert!(Preview::build(&root, vec![row.clone()]).is_err());
        fs::write(
            root.join("mods/special/data/craft_resources.xml"),
            "<items><resource name='mushroom-pies'/><resource name='Ent-mushroom_tree'/>\
             <resource name='a--b'/><resource name='../bad'/></items>",
        )
        .unwrap();
        let available = material_ids(&root);
        assert_eq!(available.len(), 4);
        assert!(ids.iter().all(|id| available.contains(*id)));
        let p = Preview::build(&root, vec![row.clone()]).unwrap();
        let out = p
            .publish(&root, &temp.path().join("out"), vec![], &p.doc.revision)
            .unwrap();
        let copy = Path::new(out["folder"].as_str().unwrap()).join(&row.file);
        let rows = super::super::parse_file(&copy, &BTreeMap::new()).unwrap();
        assert_eq!(rows[row.index]["editable"], true);
        let raw = fs::read_to_string(&copy).unwrap();
        assert!(raw.contains("mushroom-pies-1,iron-2,wood-5,Ent-mushroom_tree-9"));
        assert_eq!(fs::read_to_string(root.join(&row.file)).unwrap(), XML);
        let doc = fs::read_to_string(out["project_path"].as_str().unwrap()).unwrap();
        assert_eq!(Preview::import(&root, &doc).unwrap().doc, p.doc);
    }

    #[test]
    fn reject_invalid_material_duplicate_position_ambiguous_path_and_wrong_original() {
        let (_temp, root, rows) = fixture();
        let mut repeated = rows.clone();
        repeated.push(repeated[0].clone());
        assert!(Preview::build(&root, repeated).is_err());
        for n in 0..9 {
            let mut c = rows[0].clone();
            match n {
                0 => c.id = "other".into(),
                1 => c.index = 5,
                2 => c.file = "../data/recipes.xml".into(),
                3 => c.file_revision = "bad".into(),
                4 => c.after[0] = "fake".into(),
                5 => c.after[0] = "<bad>".into(),
                6 => c.before[1] = "wood".into(),
                7 => c.after = c.before.clone(),
                _ => c.file = "data/missing.xml".into(),
            }
            assert!(Preview::build(&root, vec![c]).is_err(), "{n}");
        }
        let mut c = rows[1].clone();
        let raw = XML.replace("wood-7", "wood-1");
        c.file_revision = digest(raw.as_bytes());
        c.before[6].clear();
        fs::write(root.join(&c.file), raw).unwrap();
        assert!(Preview::build(&root, vec![c]).is_err());
    }
    #[test]
    fn disallow_installation_save_tree_changed_source_and_mismatched_review() {
        let (temp, root, rows) = fixture();
        let p = Preview::build(&root, rows).unwrap();
        let original = &p.doc.revision;
        let save = temp.path().join("saves");
        fs::create_dir(&save).unwrap();
        assert!(p
            .publish(&root, &root.join("copies"), vec![], original)
            .is_err());
        assert!(p
            .publish(&root, &save.join("copies"), vec![save.clone()], original)
            .is_err());
        let output = temp.path().join("output");
        assert!(p.publish(&root, &output, vec![], "other").is_err());
        fs::write(root.join("data/recipes.xml"), "updated").unwrap();
        assert!(p.publish(&root, &output, vec![], original).is_err());
        assert!(!output.exists() && !root.join("copies").exists() && !save.join("copies").exists());
    }

    #[test]
    fn review_folder_rejects_wrong_contents_paths_manifest_and_source_drift() {
        let (temp, root, mut changes) = fixture();
        changes[0].after[1] = "wood".into();
        let p = Preview::build(&root, changes).unwrap();
        let rev = &p.doc.revision;
        let out = temp.path().join("out");
        let result = p.publish(&root, &out, vec![], rev).unwrap();
        let dir = temp.path().join("移到其他目录的副本");
        fs::rename(result["folder"].as_str().unwrap(), &dir).unwrap();
        let check = || verify::check(&root, &dir, rev);
        let manifest = dir.join("recipe-project.json");
        let saved = fs::read(&manifest).unwrap();
        let main = dir.join("data/recipes.xml");
        let other = dir.join("mods/special/data/recipes.xml");
        let a = fs::read(&main).unwrap();
        let b = fs::read(&other).unwrap();
        assert_ne!(a, b);
        let ok = check().unwrap();
        assert_eq!(ok["verified_files"], 2);
        assert_eq!(ok["verified_bytes"], a.len() + b.len());
        assert_eq!(ok["changed_recipes"], 4);
        assert_eq!(ok["unchanged"], 2);
        assert!(verify::check(&root, &dir, "another")
            .unwrap_err()
            .contains("当前预览"));
        assert!(verify::check(&root, &out, rev).is_err());
        fs::write(&main, &b).unwrap();
        fs::write(&other, &a).unwrap();
        assert!(check().unwrap_err().contains("recipes.xml"));
        fs::write(&main, &a).unwrap();
        fs::write(&other, XML).unwrap();
        assert!(check().unwrap_err().contains("原文件"));
        fs::write(&other, &b[..b.len() - 1]).unwrap();
        assert!(check().unwrap_err().contains("不符"));
        fs::write(&other, vec![0; 4096]).unwrap();
        assert!(check().unwrap_err().contains("过大"));
        fs::remove_file(&other).unwrap();
        assert!(check().unwrap_err().contains("缺少文件"));
        fs::write(&other, &b).unwrap();
        let extra = dir.join("mods/special/data/extra.xml");
        fs::write(&extra, b"unlisted").unwrap();
        assert!(check().unwrap_err().contains("extra.xml"));
        fs::remove_file(&extra).unwrap();
        fs::create_dir(&extra).unwrap();
        assert!(check().unwrap_err().contains("清单外"));
        fs::remove_dir(&extra).unwrap();
        for bad in [vec![0xff], b"{}".to_vec(), vec![b' '; MAX_PROJECT + 1]] {
            fs::write(&manifest, bad).unwrap();
            assert!(check().is_err());
        }
        fs::write(&manifest, &saved).unwrap();
        check().unwrap();
        fs::write(
            root.join("data/recipes.xml"),
            XML.replace("iron-3", "wood-3"),
        )
        .unwrap();
        assert!(check().unwrap_err().contains("变化"));
        assert_eq!(fs::read(main).unwrap(), a);
        assert_eq!(fs::read(other).unwrap(), b);
        assert_eq!(fs::read(manifest).unwrap(), saved);
    }

    #[test]
    fn all_installed_sources_when_configured() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let folder = PathBuf::from(data);
        let root = folder.parent().unwrap();
        let paths = recipe_files_in(root);
        let mut changes = Vec::new();
        let materials = material_ids(root);
        assert!(materials.contains("wood"));
        let mut hyphens = materials.iter().filter(|id| id.contains('-'));
        let mut tested = BTreeSet::new();
        let catalog = super::super::materials(root, &super::super::display_names(Some(root)));
        assert_eq!(catalog.len(), materials.len());
        assert!(catalog
            .iter()
            .zip(&materials)
            .all(|(row, id)| row["id"] == *id));
        for path in &paths {
            let all = super::super::parse_file(path, &BTreeMap::new()).unwrap();
            for row in all.iter().filter(|r| r["editable"] == true).take(2) {
                let key = row["key"].as_str().unwrap();
                let id = row["id"].as_str().unwrap();
                let detail = super::super::detail(&paths, id, Some(key)).unwrap();
                let before: Grid = serde_json::from_value(detail["grid"].clone()).unwrap();
                let mut after = before.clone();
                after[8] = if let Some(id) = hyphens.next() {
                    tested.insert(id.clone());
                    assert_ne!(&before[8], id);
                    id.clone()
                } else if after[8] == "wood" {
                    String::new()
                } else {
                    "wood".into()
                };
                changes.push(Change {
                    file: source(path),
                    index: row["index"].as_u64().unwrap() as usize,
                    file_revision: row["file_revision"].as_str().unwrap().into(),
                    id: id.into(),
                    before,
                    after,
                    output_count: None,
                    before_output_count: None,
                });
            }
        }
        let p = Preview::build(root, changes).unwrap();
        let temp = tempdir().unwrap();
        let result = p
            .publish(root, &temp.path().join("out"), vec![], &p.doc.revision)
            .unwrap();
        let doc = fs::read_to_string(result["project_path"].as_str().unwrap()).unwrap();
        assert_eq!(Preview::import(root, &doc).unwrap().doc, p.doc);
        let folder = Path::new(result["folder"].as_str().unwrap());
        let verified = verify::check(root, folder, &p.doc.revision).unwrap();
        assert_eq!(verified["verified_files"], paths.len());
        assert_eq!(verified["changed_recipes"], p.doc.project.changes.len());
        assert_eq!(verified["changed_cells"], p.doc.project.changed_cells);
        assert_eq!(
            verified["verified_bytes"],
            p.sources.iter().map(|s| s.updated.len()).sum::<usize>()
        );
        let mut checked = 0;
        for s in &p.sources {
            let copy = folder.join(&s.relative);
            let rows = super::super::parse_file(&s.path, &BTreeMap::new()).unwrap();
            let after = super::super::parse_file(&copy, &BTreeMap::new()).unwrap();
            assert_eq!(rows.len(), after.len());
            for (a, b) in rows.iter().zip(after.iter()) {
                let changed = p
                    .doc
                    .project
                    .changes
                    .iter()
                    .any(|u| a["file"] == u.file && a["index"] == u.index);
                assert_eq!(a["id"], b["id"]);
                assert_eq!(a["ingredients"] != b["ingredients"], changed);
                if changed {
                    let expected = p
                        .doc
                        .project
                        .changes
                        .iter()
                        .find(|u| a["file"] == u.file && a["index"] == u.index)
                        .unwrap();
                    let mut cells = Grid::default();
                    for item in b["ingredients"].as_array().unwrap() {
                        cells[item["slot"].as_u64().unwrap() as usize - 1] =
                            item["id"].as_str().unwrap().into();
                    }
                    assert_eq!(cells, expected.after);
                    assert_eq!(b["editable"], true);
                }
                if !changed {
                    checked += 1;
                }
            }
        }
        assert_eq!(paths.len(), p.sources.len());
        assert_eq!(verified["unchanged"], checked);
        eprintln!("recipe folder: {verified}, hyphenated IDs: {tested:?}");
        p.recheck(root).unwrap();
        eprintln!(
            "recipe copies: {} files, {} edited, {} preserved, {} resource IDs",
            paths.len(),
            p.doc.project.changes.len(),
            checked,
            materials.len()
        );
    }
}
