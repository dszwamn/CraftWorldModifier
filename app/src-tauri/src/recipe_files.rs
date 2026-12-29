//! XML identities use the source plus occurrence, even for repeated IDs within one mod.
pub(super) mod copy;
mod save_contract;
use super::{
    grid_from_ingredients, ingredients_from_grid, parse_ingredients, parse_produce,
    save_snapshots::digest,
};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

type Result<T> = std::result::Result<T, String>;
static SYNC: Mutex<()> = Mutex::new(());

fn source(path: &Path) -> String {
    // Preserve nested package names so two workshop folders cannot share
    // a label or fall back to the base game's data/recipes.xml.
    if let Some(mods) = path.ancestors().find(|dir| {
        dir.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("mods"))
    }) {
        if let Ok(rel) = path.strip_prefix(mods) {
            return format!("mods/{}", rel.to_string_lossy().replace('\\', "/"));
        }
    }
    format!(
        "data/{}",
        path.file_name().unwrap_or_default().to_string_lossy()
    )
}

fn file_key(path: &Path) -> String {
    digest(path.to_string_lossy().as_bytes())
}

fn text(bytes: &[u8]) -> Result<&str> {
    std::str::from_utf8(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes))
        .map_err(|_| "配方文件不是有效 UTF-8".to_owned())
}

fn nodes<'a, 'b>(
    doc: &'a roxmltree::Document<'b>,
) -> impl Iterator<Item = roxmltree::Node<'a, 'b>> {
    doc.descendants().filter(|n| n.has_tag_name("recipe"))
}

type Labels = std::collections::BTreeMap<String, String>;

/// Recipe-only IDs must not turn into inventory slots or selectable materials.
pub(super) fn display_names(root: Option<&Path>) -> Labels {
    let mut names = Labels::from_iter(super::item_display_names_in(root, &super::read_config()));
    // Match known XML spelling variants for display only. Keep the literal IDs in the grid.
    for (recipe, resource) in [
        ("new_year's_shelf", "new_years_shelf"),
        ("enemy's_rage", "enemys_rage"),
        ("ailen_door", "alien_door"),
    ] {
        if let Some(name) = names.get(resource).cloned() {
            names.entry(recipe.into()).or_insert(name);
        }
    }
    for line in include_str!("data/recipe_labels_zh.txt").lines() {
        if let Some((id, title)) = line.split_once('=') {
            names
                .entry(id.trim().to_lowercase())
                .or_insert_with(|| title.trim().to_owned());
        }
    }
    names
}

fn label<'a>(id: &'a str, names: &'a Labels) -> &'a str {
    names
        .get(&id.trim().to_lowercase())
        .map(String::as_str)
        .unwrap_or(id)
}

fn parse_file(path: &Path, names: &Labels) -> Result<Vec<Value>> {
    let bytes = fs::read(path).map_err(|e| e.to_string())?;
    let (_, view) = crate::xml_copy::view(&bytes)?;
    let doc = roxmltree::Document::parse(&view).map_err(|e| e.to_string())?;
    let hash = digest(&bytes);
    let prefix = file_key(path);
    let file = source(path);
    let mut rows = vec![];
    for (index, n) in nodes(&doc).enumerate() {
        let id = n.attribute("name").unwrap_or("").trim();
        let (output, count) = parse_produce(n.attribute("produce").unwrap_or(""));
        if id.is_empty() || output.is_empty() {
            continue;
        }
        let raw = n.attribute("ingredients").unwrap_or("");
        let ingredients = parse_ingredients(raw)
            .into_iter()
            .map(|(id, slot)| json!({"name":label(&id,names),"id":id,"slot":slot}))
            .collect::<Vec<_>>();
        let mut slots = std::collections::HashSet::new();
        let editable = raw.split(',').filter(|s| !s.trim().is_empty()).count() == ingredients.len()
            && ingredients.iter().all(|v| {
                v["slot"]
                    .as_i64()
                    .is_some_and(|i| (1..=9).contains(&i) && slots.insert(i))
                    && valid_id(v["id"].as_str().unwrap_or(""))
            });
        let station = n.attribute("craft_need").unwrap_or("").trim();
        rows.push(json!({
            "key":format!("{prefix}:{index}"),"file_revision":hash,"file":file,"index":index,
            "id":id,"output":output,"output_count":count,"name":label(&output,names),
            "group":n.attribute("group").and_then(|v|v.parse::<i32>().ok()),
            "require":n.attribute("require").unwrap_or(""),"craft_need":station,"craft_need_name":label(station,names),
            "save":n.attribute("save")==Some("true"),"ingredients":ingredients,"editable":editable
        }));
    }
    Ok(rows)
}

/// File definitions are evidence of a reference, not proof a world has that tree enabled.
pub(super) fn tech_index(files: &[PathBuf]) -> Value {
    use std::collections::{BTreeMap, BTreeSet};
    let mut links = BTreeMap::<String, BTreeMap<String, BTreeSet<String>>>::new();
    let mut add = |name: String, nodes: Vec<super::TechNodeDef>| {
        for node in nodes {
            for recipe in node.recipes {
                links
                    .entry(recipe.to_lowercase())
                    .or_default()
                    .entry(node.id.to_lowercase())
                    .or_default()
                    .insert(name.clone());
            }
        }
    };
    for file in files {
        add(source(file), super::parse_tech_file(file));
    }
    if files.is_empty() {
        if let Some(trees) = super::embedded_catalogs()["tech_trees"].as_object() {
            for (name, contents) in trees {
                if let Some(csv) = contents.as_str() {
                    add(format!("内嵌/{name}"), super::parse_tech_text(csv));
                }
            }
        }
    }
    let titles = &super::embedded_catalogs()["tech_titles"];
    let mut index = serde_json::Map::new();
    for (recipe, nodes) in links {
        let rows = nodes
            .into_iter()
            .map(|(id, files)| {
                let name = titles[&id].as_str().unwrap_or(&id);
                json!({"id":id,"name":name,"files":files})
            })
            .collect();
        index.insert(recipe, Value::Array(rows));
    }
    Value::Object(index)
}

pub(super) fn catalog(files: &[PathBuf]) -> Result<(Vec<Value>, usize)> {
    catalog_with_names(
        files,
        &display_names(super::local_data::file_root().as_deref()),
    )
    .map(|catalog| (catalog.rows, catalog.loaded))
}

pub(super) struct FileCatalog {
    pub rows: Vec<Value>,
    pub loaded: usize,
    pub skipped: Vec<String>,
}

pub(super) fn catalog_with_names(files: &[PathBuf], names: &Labels) -> Result<FileCatalog> {
    if files.is_empty() {
        return Err("没有找到本地配方 XML，请在设置中检查游戏目录".into());
    }
    let mut rows = vec![];
    let mut skipped = Vec::new();
    for path in files {
        match parse_file(path, names) {
            Ok(parsed) => rows.extend(parsed),
            Err(error) => skipped.push(format!("{} · {error}", source(path))),
        }
    }
    let loaded = files.len() - skipped.len();
    if loaded == 0 || (rows.is_empty() && !skipped.is_empty()) {
        return Err(format!("没有可读取的配方，{}", skipped[0]));
    }
    let mut counts = HashMap::<String, usize>::new();
    for row in &rows {
        *counts
            .entry(row["id"].as_str().unwrap().to_lowercase())
            .or_default() += 1;
    }
    for row in &mut rows {
        row["duplicates"] = json!(counts[&row["id"].as_str().unwrap().to_lowercase()]);
    }
    rows.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Ok(FileCatalog {
        rows,
        loaded,
        skipped,
    })
}

/// A recipe may both consume and produce the same item. Keep both links
/// and preserve the file key even when two recipes have the same name.
pub(super) fn item_links(rows: &[Value], wanted: &str) -> (Vec<Value>, Vec<Value>) {
    let matches = |id: &Value| id.as_str().is_some_and(|v| v.eq_ignore_ascii_case(wanted));
    let mut made = Vec::new();
    let mut used = Vec::new();
    for row in rows {
        let output = matches(&row["output"]);
        let ingredient = row["ingredients"]
            .as_array()
            .is_some_and(|items| items.iter().any(|part| matches(&part["id"])));
        if output || ingredient {
            let mut link = row.clone();
            link["recipe_id"] = row["id"].clone();
            if output {
                made.push(link.clone());
            }
            if ingredient {
                used.push(link);
            }
        }
    }
    (made, used)
}

#[test]
fn localized_recipes_keep_exact_recipe_and_material_ids() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("recipes.xml");
    fs::write(
        &file,
        r#"<root><recipe name="Gate_main" produce="Gate_main=2"
        ingredients="Ent-mushroom_tree-1,Fishborn_statue_01-3" craft_need="lab"/>
        <recipe name="New_Year&apos;s_shelf" produce="New_Year&apos;s_shelf"/></root>"#,
    )
    .unwrap();
    let names = display_names(Some(dir.path()));
    let rows = parse_file(&file, &names).unwrap();
    assert_eq!(rows[0]["name"], "主传送门");
    assert_eq!(rows[0]["output"], "Gate_main");
    assert_eq!(rows[0]["output_count"], 2);
    assert_eq!(rows[0]["ingredients"][0]["name"], "蘑菇人树");
    assert_eq!(rows[0]["ingredients"][0]["id"], "Ent-mushroom_tree");
    assert_eq!(rows[0]["ingredients"][1]["name"], "蜥蜴人雕像");
    assert_eq!(rows[0]["craft_need_name"], "实验室");
    assert_eq!(rows[1]["id"], "New_Year's_shelf");
    assert!(super::resource_catalog::has_chinese(
        rows[1]["name"].as_str().unwrap()
    ));
    assert_eq!(label("new_mod_id", &names), "new_mod_id");
}

#[test]
fn links_preserve_duplicate_outputs_and_only_count_each_recipe_once() {
    let rows = [
        json!({"id":"a","key":"s:0","output":"X","ingredients":[{"id":"x"},{"id":"X"}]}),
        json!({"id":"a","key":"s:1","output":"x","ingredients":[]}),
        json!({"id":"b","key":"s:2","output":"z","ingredients":[{"id":"x"}]}),
    ];
    let (made, used) = item_links(&rows, "x");
    assert_eq!(
        made,
        [rows[0].clone(), rows[1].clone()].map(|mut r| {
            r["recipe_id"] = json!("a");
            r
        })
    );
    assert_eq!(used.len(), 2);
    assert_eq!(used[0]["key"], "s:0");
    assert_eq!(used[1]["key"], "s:2");
}

pub(super) fn resolve<'a>(rows: &'a [Value], selector: &str) -> Result<&'a Value> {
    if let Some(row) = rows.iter().find(|r| r["key"] == selector) {
        return Ok(row);
    }
    let mut found = rows.iter().filter(|r| {
        r["id"]
            .as_str()
            .is_some_and(|v| v.eq_ignore_ascii_case(selector))
    });
    let row = found.next().ok_or("没有找到这条配方，请刷新目录")?;
    if found.next().is_some() {
        return Err("存在同名配方，请选择具体来源和条目".into());
    }
    Ok(row)
}

fn locate<'a>(files: &'a [PathBuf], key: &str) -> Result<(&'a Path, usize)> {
    let (prefix, index) = key.split_once(':').ok_or("请选择配方来源")?;
    let file = files
        .iter()
        .find(|p| file_key(p) == prefix)
        .ok_or("配方来源已变化，请刷新目录")?;
    Ok((file, index.parse().map_err(|_| "配方序号无效")?))
}

pub(super) fn detail(files: &[PathBuf], id: &str, key: Option<&str>) -> Result<Value> {
    let mut row = if let Some(key) = key {
        let (path, _) = locate(files, key)?;
        let names = display_names(super::local_data::file_root().as_deref());
        resolve(&parse_file(path, &names)?, key)?.clone()
    } else {
        resolve(&catalog(files)?.0, id)?.clone()
    };
    if !row["id"].as_str().unwrap().eq_ignore_ascii_case(id) {
        return Err("配方条目已变化，请刷新目录".into());
    }
    let mut cells = vec![json!({"id":"","name":""}); 9];
    for item in row["ingredients"].as_array().unwrap() {
        if let Some(i) = item["slot"].as_u64().filter(|n| (1..=9).contains(n)) {
            cells[i as usize - 1] = item.clone();
        }
    }
    row["grid"] = json!(cells.iter().map(|v| &v["id"]).collect::<Vec<_>>());
    row["cells"] = json!(cells);
    row["ok"] = json!(true);
    row["scope"] = json!("本地 XML");
    Ok(row)
}

// History can supply a previous grid for editing, never a path to write.
// Reuse only the last verified change to this exact XML occurrence. A file from
// another installation or a later edit invalidates the shortcut.
fn previous_record<'a>(row: &Value, history: &'a [Value]) -> Option<&'a Value> {
    let record = history.iter().find(|r| {
        r["key"].as_str().is_some()
            && r["key"] == row["key"]
            && r["index"] == row["index"]
            && r["recipe"] == row["id"]
    })?;
    if row["file_revision"].as_str()?.len() != 64
        || record["file_revision"] != row["file_revision"]
        || row["grid"] != record["grid"]
        || (row["output_count"].is_number()
            && record["output_count"].is_number()
            && row["output_count"] != record["output_count"])
        || record["readback_ok"] != true
    {
        return None;
    }
    Some(record)
}

fn previous_grid(row: &Value, history: &[Value]) -> Option<Vec<String>> {
    let record = previous_record(row, history)?;
    let raw = record["before"].as_str()?;
    let grid = grid_from_ingredients(raw);
    let count = raw.split(',').filter(|s| !s.trim().is_empty()).count();
    if count != grid.iter().filter(|id| !id.is_empty()).count() {
        return None;
    }
    normalize_grid(&grid).ok()
}

pub(super) fn editor_detail(files: &[PathBuf], id: &str, key: Option<&str>) -> Result<Value> {
    let mut row = detail(files, id, key)?;
    if let Some(log) = super::read_config()["recipe_edit_log"].as_array() {
        if let Some(before) = previous_grid(&row, log) {
            if let Some(count) =
                previous_record(&row, log).and_then(|r| r["before_output_count"].as_u64())
            {
                row["previous_output_count"] = json!(count);
            }
            row["previous_grid"] = json!(before);
        }
    }
    Ok(row)
}

fn valid_id(s: &str) -> bool {
    // Only the final hyphen separates a material from its grid position.
    s.len() <= 512
        && s.split(['-', ':', '.'])
            .all(|part| !part.is_empty() && part.chars().all(|v| v.is_alphanumeric() || v == '_'))
}

fn normalize_grid(grid: &[String]) -> Result<Vec<String>> {
    if grid.len() != 9 {
        return Err("需要完整的 3×3 九宫格".into());
    }
    grid.iter()
        .enumerate()
        .map(|(index, value)| {
            let value = value.trim();
            if !value.is_empty() && !valid_id(value) {
                return Err(format!("第 {} 格包含无效的材料 ID", index + 1));
            }
            Ok(value.to_owned())
        })
        .collect()
}

pub(super) fn materials(root: &Path, names: &Labels) -> Vec<Value> {
    copy::material_ids(root)
        .into_iter()
        .map(|id| json!({"id": id, "name": label(&id, names)}))
        .collect()
}

fn ingredient_patch(
    xml: &str,
    range: std::ops::Range<usize>,
    payload: &str,
) -> Result<(std::ops::Range<usize>, String)> {
    let end = super::recipe_start_tag_end(xml, range.start, range.end)?;
    if let Some(value) = super::recipe_attribute_value_range(xml, range.start, end, "ingredients")?
    {
        Ok((value, payload.to_owned()))
    } else {
        let pos = xml[..end].trim_end().trim_end_matches('/').len();
        Ok((pos..pos, format!(" ingredients=\"{payload}\"")))
    }
}

// Patch only the suffix of produce. The recipe name can differ from the
// output id, and the exact spelling/quoting in the selected XML must survive.
fn output_patch(
    xml: &str,
    node: roxmltree::Node<'_, '_>,
    count: u32,
) -> Result<(std::ops::Range<usize>, String)> {
    if !(1..=ctw_game::recipes::MAX_OUTPUT_COUNT).contains(&count) {
        return Err("每次产出须为 1 至 1,000,000 的整数".into());
    }
    let tag = node.range();
    let end = super::recipe_start_tag_end(xml, tag.start, tag.end)?;
    let attr = super::recipe_attribute_value_range(xml, tag.start, end, "produce")?
        .ok_or("配方缺少产物")?;
    let raw = &xml[attr.clone()];
    let current = node.attribute("produce").ok_or("配方缺少产物")?;
    let raw_id = raw.split('=').next().unwrap_or_default().trim_end();
    let id = current.split('=').next().unwrap_or_default().trim();
    if id.is_empty()
        || (current.contains('=') != raw.contains('='))
        || current
            .split_once('=')
            .is_some_and(|(_, n)| n.trim().parse::<u32>().ok().is_none_or(|v| v == 0))
    {
        return Err("产物格式无法识别，未改动配方".into());
    }
    let replacement = if count == 1 {
        String::new()
    } else {
        format!("={count}")
    };
    Ok((
        attr.start + raw_id.len()..attr.start + raw.trim_end().len(),
        replacement,
    ))
}

// An output-only edit must not reorder, insert or normalize ingredients.
fn rewrite_recipe(
    xml: &str,
    index: usize,
    id: &str,
    grid: &[String],
    count: Option<u32>,
) -> Result<(String, String, String, i32, i32)> {
    let (_, view) = crate::xml_copy::view(xml.as_bytes())?;
    let doc = roxmltree::Document::parse(&view).map_err(|e| e.to_string())?;
    let n = nodes(&doc).nth(index).ok_or("配方序号已变化")?;
    if !n
        .attribute("name")
        .is_some_and(|v| v.trim().eq_ignore_ascii_case(id))
    {
        return Err("配方与所选条目不符".into());
    }
    let before = n.attribute("ingredients").unwrap_or("");
    let (product, old_count) = parse_produce(n.attribute("produce").unwrap_or(""));
    let mut changes = Vec::new();
    let mut payload = before.to_owned();
    if grid_from_ingredients(before) != grid {
        payload = ingredients_from_grid(grid);
        changes.push(ingredient_patch(xml, n.range(), &payload)?);
    }
    let mut target = old_count;
    if let Some(quantity) = count {
        if quantity == 0 || quantity > ctw_game::recipes::MAX_OUTPUT_COUNT {
            return Err("每次产出须为 1 至 1,000,000 的整数".into());
        }
        target = quantity as i32;
        if target != old_count {
            changes.push(output_patch(xml, n, quantity)?);
        }
    }
    let mut updated = xml.to_owned();
    changes.sort_by_key(|(range, _)| std::cmp::Reverse(range.start));
    for (range, value) in changes {
        updated.replace_range(range, &value);
    }
    {
        let (_, checked) = crate::xml_copy::view(updated.as_bytes())?;
        let after = roxmltree::Document::parse(&checked).map_err(|e| e.to_string())?;
        let row = nodes(&after).nth(index).ok_or("未找到修改后的配方")?;
        if row.attribute("name") != n.attribute("name")
            || parse_produce(row.attribute("produce").unwrap_or("")) != (product, target)
            || row.attribute("ingredients").unwrap_or("") != payload
            || grid_from_ingredients(&payload) != grid
        {
            return Err("材料或产出数量校验失败，原文件未改动".into());
        }
    }
    Ok((updated, before.to_owned(), payload, old_count, target))
}

#[cfg(test)]
fn replace_entry(xml: &str, index: usize, id: &str, payload: &str) -> Result<(String, String)> {
    let (text, before, _, _, _) =
        rewrite_recipe(xml, index, id, &grid_from_ingredients(payload), None)?;
    Ok((text, before))
}

fn restore_original(path: &Path, original: &[u8]) -> Result<()> {
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(|e| e.to_string())?;
    tmp.write_all(original)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    tmp.persist(path)
        .map_err(|e| format!("无法回滚配方文件：{}", e.error))?;
    if fs::read(path).ok().as_deref() != Some(original) {
        return Err("无法确认配方文件已回滚".into());
    }
    Ok(())
}

#[cfg(test)]
fn save_one(path: &Path, index: usize, id: &str, revision: &str, grid: &[String]) -> Result<Value> {
    save_complete(path, index, id, revision, grid, None)
}

fn save_complete(
    path: &Path,
    index: usize,
    id: &str,
    revision: &str,
    grid: &[String],
    count: Option<u32>,
) -> Result<Value> {
    let grid = normalize_grid(grid)?;
    super::save_snapshots::plain(path, false)?;
    let original = fs::read(path).map_err(|e| e.to_string())?;
    if digest(&original) != revision {
        return Err("源文件自读取后已变化，请刷新目录再确认".into());
    }
    let xml = text(&original)?;
    let (updated, before, payload, old_count, target) =
        rewrite_recipe(xml, index, id, &grid, count)?;
    if updated == xml {
        return Ok(json!({"ok":true,"unchanged":true,"readback_ok":true,
            "key":format!("{}:{index}",file_key(path)),"recipe":id,"grid":grid,"output_count":target,"file_revision":revision}));
    }
    let mut bytes = original[..original.len() - xml.len()].to_vec();
    bytes.extend_from_slice(updated.as_bytes());
    let mut tmp =
        tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(|e| e.to_string())?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    let backup = path.with_file_name(format!(
        "{}.{}.bak",
        path.file_name().unwrap().to_string_lossy(),
        super::save_snapshots::unique_id()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&backup)
        .map_err(|e| format!("无法创建备份：{e}"))?;
    file.write_all(&original)
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("备份失败：{e}"))?;
    drop(file);
    if fs::read(&backup).ok() != Some(original.clone())
        || fs::read(path).ok() != Some(original.clone())
    {
        return Err("备份校验失败或源文件已变化，未替换".into());
    }
    tmp.persist(path)
        .map_err(|e| format!("文件替换失败：{e}"))?;
    if fs::read(path).ok().as_ref() != Some(&bytes) {
        let rollback = restore_original(path, &original);
        return Err(match rollback {
            Ok(()) => format!(
                "文件替换后回读失败，已恢复原文件，备份保留在 {}",
                backup.display()
            ),
            Err(error) => format!(
                "文件替换后回读失败，且{error}，请检查备份 {}",
                backup.display()
            ),
        });
    }
    Ok(
        json!({"ok":true,"at_ms":super::now_ms(),"recipe":id,"index":index,"before":before,"ingredients":payload,
        "before_output_count":old_count,"output_count":target,
        "readback_ok":true,"key":format!("{}:{index}",file_key(path)),"grid":grid,
        "file":path,"backup":backup,"files":[path],"backups":[backup],"file_revision":digest(&bytes)}),
    )
}

#[cfg(test)]
fn sync(files: &[PathBuf], id: &str, key: &str, revision: &str, grid: &[String]) -> Result<Value> {
    sync_with_output(files, id, key, revision, grid, None)
}

pub(super) fn sync_with_output(
    files: &[PathBuf],
    id: &str,
    key: &str,
    revision: &str,
    grid: &[String],
    output_count: Option<u32>,
) -> Result<Value> {
    let _lock = SYNC.lock().map_err(|_| "配方保存锁异常")?;
    let (file, index) = locate(files, key)?;
    let row = detail(files, id, Some(key))?;
    if row["editable"] != true {
        return Err("该配方的材料格式不能还原为九宫格".into());
    }
    let mut config = super::read_config_for_write()?;
    let log = config
        .as_object_mut()
        .ok_or("配置格式异常")?
        .entry("recipe_edit_log")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or("配方记录格式异常")?;
    let mut result = save_complete(file, index, id, revision, grid, output_count)?;
    if result["unchanged"] != true {
        log.insert(0, result.clone());
        log.truncate(100);
        if let Err(e) = super::write_config(&config) {
            result["warning"] = json!(format!("配方文件已保存，但记录写入失败：{e}"));
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn grid(payload: &str) -> Vec<String> {
        grid_from_ingredients(payload)
    }

    #[test]
    fn hyphenated_ingredients_round_trip_without_losing_the_slot() {
        let payload = "mushroom-pies-1,Ent-mushroom_tree-7,potion-2-red-9";
        let cells = grid(payload);
        assert_eq!(cells[0], "mushroom-pies");
        assert_eq!(cells[6], "Ent-mushroom_tree");
        assert_eq!(cells[8], "potion-2-red");
        assert!(cells.iter().filter(|s| !s.is_empty()).all(|s| valid_id(s)));
        assert_eq!(ingredients_from_grid(&cells), payload);
        assert!(valid_id(&"A".repeat(512)));
        assert!(!valid_id(&"a".repeat(513)));
        for bad in [
            "", "-", "x-", "-x", "x--y", "../x", "x/y", "x\\y", "x y", "x,y", "x=1", "x\n", "<x>",
            "x::y", "x..y", "x+1", "x–y",
        ] {
            assert!(!valid_id(bad), "{bad:?}");
        }
    }

    #[test]
    fn complete_recipe_preserves_unrelated_bytes_and_alternate_output() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("recipes.xml");
        let text="\u{feff}<root><!-- note -->\r\n<recipe name='t' produce='ale=2' ingredients='wood-5,wood-2' craft_need='oven'/>\r\n<recipe name='t' produce='beer=10' ingredients='resin-9,wood-2'/></root>";
        fs::write(&path, text).unwrap();
        let before = digest(text.as_bytes());
        let items = grid("wood-2,resin-9");
        for bad in [0, ctw_game::recipes::MAX_OUTPUT_COUNT + 1] {
            assert!(save_complete(&path, 1, "t", &before, &items, Some(bad)).is_err());
            assert_eq!(fs::read(&path).unwrap(), text.as_bytes());
        }
        let first = save_complete(&path, 1, "t", &before, &items, Some(12)).unwrap();
        assert_eq!(first["before_output_count"], 10);
        assert_eq!(first["output_count"], 12);
        assert_eq!(
            fs::read_to_string(first["backup"].as_str().unwrap()).unwrap(),
            text
        );
        let qty_only = text.replace("beer=10", "beer=12");
        assert_eq!(fs::read_to_string(&path).unwrap(), qty_only);
        assert!(save_complete(&path, 1, "t", &before, &items, Some(3)).is_err());
        let revision = first["file_revision"].as_str().unwrap();
        assert_eq!(
            save_complete(&path, 1, "t", revision, &items, Some(12)).unwrap()["unchanged"],
            true
        );
        let both = save_complete(&path, 1, "t", revision, &grid("stone-2"), Some(1)).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text.replace("beer=10", "beer")
                .replace("resin-9,wood-2", "stone-2")
        );
        assert_eq!(both["output_count"], 1);
        let again = save_complete(
            &path,
            1,
            "t",
            both["file_revision"].as_str().unwrap(),
            &grid("stone-2"),
            Some(7),
        )
        .unwrap();
        assert_eq!(again["output_count"], 7);
        assert!(fs::read_to_string(&path)
            .unwrap()
            .contains("produce='beer=7'"));
    }

    #[test]
    fn rewrite_only_the_selected_occurrence() {
        let xml="<!-- <recipe name='t'/> --><root><recipe name='t' ingredients='a-1' /><recipe name='other' ingredients='b-2'/><recipe\n name='t' produce='x' /></root>";
        let (out, _) = replace_entry(xml, 2, "T", "wood-1,stone_2-3").unwrap();
        assert_eq!(
            out,
            xml.replace(
                "produce='x' /",
                "produce='x'  ingredients=\"wood-1,stone_2-3\"/"
            )
        );
        assert!(replace_entry(xml, 1, "T", "wood-1").is_err());
        assert!(replace_entry(xml, 3, "T", "wood-1").is_err());
    }
    #[test]
    fn expanded_grid_and_rollback_are_bound_to_the_same_source_and_entry() {
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("recipes.xml");
        let original =
            b"<root><recipe name='ladder' ingredients='wood-2,wood-5' produce='ladder-1' /></root>";
        fs::write(&path, original).unwrap();
        let expanded = vec!["wood".to_string(); 9];
        let receipt = save_one(&path, 0, "ladder", &digest(original), &expanded).unwrap();
        assert_eq!(receipt["grid"], json!(expanded));
        assert_eq!(receipt["readback_ok"], true);
        let mut row = json!({"id":"ladder","index":0,"key":receipt["key"],"grid":receipt["grid"],
            "file_revision":receipt["file_revision"]});
        let history = vec![receipt.clone()];
        let old = previous_grid(&row, &history).unwrap();
        assert_eq!(old, grid("wood-2,wood-5"));
        for (key, bad) in [
            ("key", json!("other:0")),
            ("index", json!(1)),
            ("id", json!("wood")),
            ("file_revision", json!("b".repeat(64))),
            ("grid", json!(old)),
        ] {
            let saved = row[key].take();
            row[key] = bad;
            assert!(previous_grid(&row, &history).is_none());
            row[key] = saved;
        }
        save_one(
            &path,
            0,
            "ladder",
            receipt["file_revision"].as_str().unwrap(),
            &old,
        )
        .unwrap();
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    #[test]
    #[ignore = "use the local XML as input, edit a copy only"]
    fn staged_installed_recipe_round_trip() {
        let source = PathBuf::from(std::env::var_os("CTW_RECIPE_SAMPLE").unwrap());
        let original = fs::read(&source).unwrap();
        let root = tempfile::tempdir().unwrap();
        let path = root.path().join("recipes.xml");
        fs::write(&path, &original).unwrap();
        let labels = Labels::new();
        let rows = parse_file(&path, &labels).unwrap();
        let ladder = rows.iter().find(|r| r["id"] == "ladder").unwrap();
        let idx = ladder["index"].as_u64().unwrap() as usize;
        let mut target = vec![String::new(); 9];
        for size in [3, 9] {
            target.fill(String::new());
            target[..size].fill("wood".to_string());
            let receipt = save_one(&path, idx, "ladder", &digest(&original), &target).unwrap();
            let parsed = parse_file(&path, &labels).unwrap();
            assert_eq!(parsed.len(), rows.len());
            assert_eq!(
                parsed
                    .iter()
                    .zip(&rows)
                    .filter(|(x, y)| x["ingredients"] != y["ingredients"])
                    .count(),
                1
            );
            let mut record = parsed.iter().find(|r| r["id"] == "ladder").unwrap().clone();
            record["grid"] = receipt["grid"].clone();
            let initial = previous_grid(&record, &[receipt.clone()]).unwrap();
            save_one(
                &path,
                idx,
                "ladder",
                receipt["file_revision"].as_str().unwrap(),
                &initial,
            )
            .unwrap();
            assert_eq!(fs::read(&path).unwrap(), original);
            println!(
                "recipe cells={size} other rows={} restored=true",
                rows.len() - 1
            );
        }
        assert_eq!(fs::read(&source).unwrap(), original);
    }

    #[test]
    fn preserve_bom_comments_and_distinct_backups() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("recipes.xml");
        let original = "\u{feff}<root><!--ABC--><recipe name='t' ingredients='a-1' /></root>";
        fs::write(&path, original).unwrap();
        let hash = digest(original.as_bytes());
        let r = save_one(&path, 0, "t", &hash, &grid("new-2")).unwrap();
        assert_eq!(
            fs::read_to_string(r["backup"].as_str().unwrap()).unwrap(),
            original
        );
        let expected = original.replace("a-1", "new-2");
        assert_eq!(fs::read_to_string(&path).unwrap(), expected);
        let s = save_one(
            &path,
            0,
            "t",
            r["file_revision"].as_str().unwrap(),
            &grid("stone-3"),
        )
        .unwrap();
        assert_ne!(s["backup"], r["backup"]);
        assert_eq!(
            fs::read_to_string(s["backup"].as_str().unwrap()).unwrap(),
            expected
        );
        assert_eq!(
            fs::read_to_string(r["backup"].as_str().unwrap()).unwrap(),
            original
        );
    }
    #[test]
    fn reject_stale_and_invalid_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("recipes.xml");
        let original = "<root><recipe name='t' produce='a' ingredients='a-1'/></root>";
        fs::write(&path, original).unwrap();
        let hash = digest(original.as_bytes());
        let mut bad = grid("wood-1");
        bad[0] = "bad' value".into();
        assert!(save_one(&path, 0, "t", &hash, &bad).is_err());
        assert!(save_one(&path, 0, "t", &hash, &bad[1..]).is_err());
        assert!(save_one(&path, 0, "t", "stale", &grid("wood-1")).is_err());
        assert_eq!(
            save_one(&path, 0, "t", &hash, &grid("a-1")).unwrap()["unchanged"],
            true
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 1);
    }

    #[test]
    fn normalize_grid_trims_cells_and_rejects_wrong_shape_or_id() {
        let input = vec![" wood ".into()]
            .into_iter()
            .chain(std::iter::repeat_n(String::new(), 8))
            .collect::<Vec<_>>();
        let normalized = normalize_grid(&input).unwrap();
        assert_eq!(normalized[0], "wood");
        assert_eq!(normalized.len(), 9);

        assert!(normalize_grid(&input[..8]).is_err());
        let mut invalid = input;
        invalid[4] = "wood/stone".into();
        assert!(normalize_grid(&invalid).is_err());
    }

    #[test]
    fn restore_original_replaces_a_tampered_recipe_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("recipes.xml");
        let original = b"<root><recipe name='t'/></root>";
        fs::write(&path, b"tampered").unwrap();

        restore_original(&path, original).unwrap();

        assert_eq!(fs::read(&path).unwrap(), original);
    }
    #[test]
    fn identity_across_files_and_within_a_mod() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = [
            tmp.path().join("data/recipes.xml"),
            tmp.path().join("mods/sample/data/recipes.xml"),
        ];
        for path in &paths {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path,"<root><!--<recipe name='old'/>--><recipe name='t'\n produce='out=4' ingredients='a-1,b-2'/><recipe name='t' produce='out' ingredients='c-3'/></root>").unwrap();
        }
        let rows = catalog(&paths).unwrap().0;
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0]["output_count"], 4);
        assert!(resolve(&rows, "t").is_err());
        assert!(detail(&paths, "t", None).is_err());
        assert!(detail(&paths, "t", Some("../foo.xml:2")).is_err());
        assert!(detail(&paths, "wrong", rows[3]["key"].as_str()).is_err());
        assert_eq!(rows[3]["file"], "mods/sample/data/recipes.xml");
        assert_eq!(rows[3]["duplicates"], 4);
        for (i, row) in rows.iter().enumerate() {
            let v = detail(&paths, "t", row["key"].as_str()).unwrap();
            assert_eq!(v["key"], row["key"]);
            assert_eq!(v["grid"][2], if i % 2 == 0 { "" } else { "c" });
        }
    }
    #[test]
    fn tech_references_group_files_without_claiming_live_unlocks() {
        let dir = tempfile::tempdir().unwrap();
        let files = [
            dir.path().join("default_techtree.csv"),
            dir.path().join("alt_techtree.csv"),
        ];
        for path in &files {
            fs::write(
                path,
                "level:2|basic_timber_works,ladder,ladder;|other,ladder",
            )
            .unwrap();
        }
        let index = tech_index(&files);
        let ladder = index["ladder"].as_array().unwrap();
        assert_eq!(ladder.len(), 2);
        assert_eq!(ladder[0]["files"].as_array().unwrap().len(), 2);
        assert_ne!(ladder[0]["name"], "basic_timber_works");
        assert!(tech_index(&[])["ladder"][0]["files"][0]
            .as_str()
            .unwrap()
            .starts_with("内嵌/"));
    }

    #[test]
    fn isolated_sync_records_only_the_selected_entry() {
        if let Some(root) = std::env::var_os("CTW_RECIPE_SANDBOX") {
            let dir = PathBuf::from(root);
            assert!(super::super::config_path().unwrap().starts_with(&dir));
            assert_eq!(fs::read(dir.join("fixture")).unwrap(), b"ctw-test");
            let paths = [
                dir.join("data/recipes.xml"),
                dir.join("mods/demo/data/recipes.xml"),
            ];
            let xml="<root><recipe name='dup' produce='a' ingredients='x-2'/><recipe name='dup' produce='b' ingredients='y-4'/></root>";
            for path in &paths {
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(path, xml).unwrap();
            }
            let rows = catalog(&paths).unwrap().0;
            let key = rows[3]["key"].as_str().unwrap();
            let revision = rows[3]["file_revision"].as_str().unwrap();
            let target = grid("wood-9");
            super::super::write_config(&json!({"other":"keep","recipe_edit_log":false})).unwrap();
            assert!(sync(&paths, "dup", key, revision, &target).is_err());
            assert_eq!(fs::read_to_string(&paths[1]).unwrap(), xml);
            super::super::write_config(
                &json!({"other":"keep","recipe_edit_log":vec![json!({"old":1});100]}),
            )
            .unwrap();
            let result = sync(&paths, "dup", key, revision, &target).unwrap();
            assert_eq!(fs::read_to_string(&paths[0]).unwrap(), xml);
            assert_eq!(
                fs::read_to_string(&paths[1]).unwrap(),
                xml.replace("y-4", "wood-9")
            );
            assert_eq!(
                fs::read_to_string(result["backup"].as_str().unwrap()).unwrap(),
                xml
            );
            assert!(sync(&paths, "dup", key, revision, &target).is_err());
            let log = super::super::get_recipe_edit_log();
            assert_eq!(log["log"].as_array().unwrap().len(), 100);
            assert_eq!(log["log"][0]["before"], "y-4");
            assert_eq!(log["log"][0]["index"], 1);
            assert_eq!(super::super::read_config()["other"], "keep");
            fs::write(dir.join("passed"), b"ok").unwrap();
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("fixture"), b"ctw-test").unwrap();
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .env("LOCALAPPDATA", dir.path())
            .env("CTW_RECIPE_SANDBOX", dir.path())
            .args([
                "--exact",
                "recipe_files::tests::isolated_sync_records_only_the_selected_entry",
            ])
            .status()
            .unwrap();
        assert!(status.success() && dir.path().join("passed").is_file());
    }

    #[test]
    fn game_recipe_file_round_trip_on_temporary_copy_when_configured() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let data = PathBuf::from(data);
        let files = super::super::recipe_files_in(data.parent().unwrap());
        let (rows, n) = catalog(&files).unwrap();
        let trees = super::super::tech_tree_files_in(data.parent().unwrap());
        let index = tech_index(&trees);
        eprintln!(
            "real recipes: {} tech files, {} referenced recipes",
            trees.len(),
            index.as_object().unwrap().len()
        );
        assert!(index["ladder"].is_array());
        let (made, used) = item_links(&rows, "LADDER");
        assert!(!made.is_empty());
        for hit in made.iter().chain(&used) {
            let row = resolve(&rows, hit["key"].as_str().unwrap()).unwrap();
            assert_eq!(row["id"], hit["recipe_id"]);
            assert_eq!(row["file_revision"], hit["file_revision"]);
        }
        eprintln!(
            "real recipes: ladder produced by {}, used in {}",
            made.len(),
            used.len()
        );
        let dup = rows.iter().filter(|r| r["duplicates"] != 1).count();
        let invalid = rows.iter().filter(|r| r["editable"] != true).count();
        eprintln!(
            "real recipes: {n} files, {} entries, {dup} repeated rows, {invalid} unsupported",
            rows.len()
        );
        assert!(!rows.is_empty());
        let mut keys = std::collections::HashSet::new();
        for row in &rows {
            assert!(keys.insert(row["key"].as_str().unwrap()));
        }
        let tmp = tempfile::tempdir().unwrap();
        for path in &files {
            let original = fs::read(path).unwrap();
            let file_rows = parse_file(path, &Default::default()).unwrap();
            let Some(row) = file_rows.iter().rev().find(|r| r["editable"] == true) else {
                continue;
            };
            let id = row["id"].as_str().unwrap();
            let index = row["index"].as_u64().unwrap() as usize;
            let copy = tmp.path().join(format!("{}.xml", file_key(path)));
            fs::write(&copy, &original).unwrap();
            let saved = save_one(
                &copy,
                index,
                id,
                row["file_revision"].as_str().unwrap(),
                &grid("wood-1,wood-5,wood-9"),
            )
            .unwrap();
            let after = parse_file(&copy, &Default::default()).unwrap();
            assert_eq!(file_rows.len(), after.len());
            for (a, b) in file_rows.iter().zip(after.iter()) {
                if a["index"] == index {
                    assert_eq!(b["ingredients"].as_array().unwrap().len(), 3);
                } else {
                    assert_eq!(a["ingredients"], b["ingredients"]);
                }
            }
            assert_eq!(
                fs::read(saved["backup"].as_str().unwrap()).unwrap(),
                original
            );
            assert_eq!(fs::read(path).unwrap(), original);
        }
    }
}

#[test]
fn one_bad_mod_does_not_hide_other_recipes_or_become_an_edit_target() {
    let temp = tempfile::tempdir().unwrap();
    let base = temp.path().join("data");
    let pack = temp.path().join("mods/pack/nested/data");
    fs::create_dir_all(&base).unwrap();
    fs::create_dir_all(&pack).unwrap();
    let original = "<root><recipe name='ladder' ingredients='wood-1' produce='ladder'/></root>";
    fs::write(base.join("recipes.xml"), original).unwrap();
    let raw = "<root><!------ 分区 ------><recipe name='ladder' ingredients='包:木头.1-3' produce='ladder=2'/></root>";
    let good = pack.join("recipes_1.xml");
    let bad = pack.join("recipes_2.xml");
    fs::write(&good, raw).unwrap();
    fs::write(&bad, "<root><recipe").unwrap();
    let files = crate::recipe_files_in(temp.path());
    let catalog = catalog_with_names(&files, &Default::default()).unwrap();
    assert_eq!(
        (catalog.loaded, catalog.rows.len(), catalog.skipped.len()),
        (2, 2, 1)
    );
    assert!(catalog.skipped[0].contains("mods/pack/nested/data/recipes_2.xml"));
    let row = catalog
        .rows
        .iter()
        .find(|r| r["output_count"] == 2)
        .unwrap();
    assert_eq!(row["file"], "mods/pack/nested/data/recipes_1.xml");
    assert_eq!(row["editable"], true);
    assert_eq!(row["duplicates"], 2);
    assert!(resolve(&catalog.rows, "ladder").is_err());
    let broken_path = files.iter().find(|p| p.ends_with("recipes_2.xml")).unwrap();
    let broken_key = format!("{}:0", file_key(broken_path));
    assert!(locate(&files, &broken_key).is_ok());
    assert!(parse_file(broken_path, &Default::default()).is_err());
    assert!(catalog_with_names(&[bad], &Default::default()).is_err());
    let mut grid = vec![String::new(); 9];
    grid[7] = "包:木头.1".into();
    let (updated, ..) = rewrite_recipe(raw, 0, "ladder", &grid, Some(3)).unwrap();
    assert_eq!(
        updated,
        raw.replace("1-3", "1-8").replace("ladder=2", "ladder=3")
    );
    assert_eq!(fs::read_to_string(good).unwrap(), raw);
}
