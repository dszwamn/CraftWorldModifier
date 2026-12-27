//! Read the game's resource metadata used by the shop and inventory UI.
//! The running process supplies stock and current quotes. This module only
//! supplies the stable definition order and native application/class group.
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ResourceMeta {
    pub order: i64,
    pub sequence: usize,
    pub category: String,
}

/// Inventory, shop and the category manager must count the same items.
pub(crate) fn display_category(
    key: &str,
    name: &str,
    overrides: &HashMap<String, String>,
    metadata: &HashMap<String, ResourceMeta>,
) -> String {
    overrides.get(key).cloned()
        .or_else(|| metadata.get(key).map(|meta| meta.category.clone()))
        .unwrap_or_else(|| crate::categorize_item(key, name).to_string())
}

fn category(application: &str, class: &str) -> String {
    match application.trim().to_ascii_lowercase().as_str() {
        "mining" => "资源/材料".into(),
        "halfstuff" => "半成品".into(),
        "food" => "食物/饮品".into(),
        "furniture" => "家具/装饰".into(),
        "block" => "建筑/设施".into(),
        "money" => "货币".into(),
        "equip" => match class.trim().to_ascii_lowercase().as_str() {
            "weapon" => "武器".into(),
            "axe" | "pick" => "工具".into(),
            "helmet" | "armor" | "boots" => "防具/装备".into(),
            _ => "装备/物品".into(),
        },
        _ => "其它".into(),
    }
}

pub(crate) fn load(root: Option<&Path>) -> HashMap<String, ResourceMeta> {
    let Some(root) = root else {
        return HashMap::new();
    };
    let paths = crate::equipment_resources::numbered_files(root, "craft_resources");
    let mut result = HashMap::new();
    let mut sequence = 0usize;
    for path in paths {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok((_, text)) = crate::xml_copy::view(&bytes) else {
            continue;
        };
        let Ok(document) = roxmltree::Document::parse(&text) else {
            continue;
        };
        for node in document
            .descendants()
            .filter(|node| node.has_tag_name("resource"))
        {
            let Some(id) = node.attribute("name").map(str::trim) else {
                continue;
            };
            if id.is_empty() {
                continue;
            }
            let order = node
                .attribute("order")
                .and_then(|value| value.trim().parse::<i64>().ok())
                .unwrap_or(10_000_000 + sequence as i64);
            let meta = ResourceMeta {
                order,
                sequence,
                category: category(
                    node.attribute("application").unwrap_or(""),
                    node.attribute("class").unwrap_or(""),
                ),
            };
            // Later base/mod files follow the game's resource load order and
            // replace an earlier definition with the same id.
            result.insert(id.to_ascii_lowercase(), meta);
            sequence = sequence.saturating_add(1);
        }
    }
    result
}

/// The resource files are stable for the lifetime of a running tool. Keep one
/// parsed copy so inventory refreshes do not repeatedly parse the game's XML
/// directory on the game thread.
pub(crate) fn cached(root: Option<&Path>) -> HashMap<String, ResourceMeta> {
    static CACHE: OnceLock<Mutex<Option<(PathBuf, HashMap<String, ResourceMeta>)>>> =
        OnceLock::new();
    let Some(root) = root else {
        return HashMap::new();
    };
    let key = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().expect("resource catalog cache poisoned");
    if let Some((cached_root, catalog)) = guard.as_ref() {
        if cached_root == &key {
            return catalog.clone();
        }
    }
    let catalog = load(Some(root));
    *guard = Some((key, catalog.clone()));
    catalog
}

fn csv_file_number(name: &str, prefix: &str) -> Option<u64> {
    let name = name.to_ascii_lowercase();
    let suffix = name.strip_prefix(prefix)?.strip_suffix(".csv")?;
    if suffix.is_empty() {
        return Some(0);
    }
    let digits = suffix.strip_prefix('_')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn collect_csv_dir(
    dir: &Path,
    prefix: &str,
    mod_key: Option<&str>,
    files: &mut Vec<(u8, String, u64, String, PathBuf)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        let Some(number) = csv_file_number(&name, prefix) else {
            continue;
        };
        files.push((
            u8::from(mod_key.is_some()),
            mod_key.unwrap_or("").to_string(),
            number,
            name,
            entry.path(),
        ));
    }
}

fn localized_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_csv_dir(&root.join("lang"), "craft_resources", None, &mut files);
    let mut dirs = vec![root.join("mods")];
    while let Some(dir) = dirs.pop() {
        let is_lang = dir
            .file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("lang"));
        if is_lang {
            let key = dir.to_string_lossy().to_ascii_lowercase();
            collect_csv_dir(&dir, "craft_resources", Some(&key), &mut files);
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            dirs.extend(entries.flatten().filter_map(|entry| {
                entry
                    .file_type()
                    .ok()
                    .filter(|kind| kind.is_dir())
                    .map(|_| entry.path())
            }));
        }
    }
    files.sort();
    files.into_iter().map(|entry| entry.4.clone()).collect()
}

fn csv_fields(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ';' if !quoted => {
                fields.push(std::mem::take(&mut field));
            }
            _ => field.push(ch),
        }
    }
    fields.push(field);
    fields
}

pub(super) fn has_chinese(text: &str) -> bool {
    text.chars()
        .any(|ch| matches!(ch, '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}'))
}

fn load_localized_rows(root: &Path) -> HashMap<String, String> {
    let mut rows = HashMap::new();
    for path in localized_files(root) {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let text = String::from_utf8_lossy(&bytes);
        let mut lines = text.lines();
        let Some(header_line) = lines.next() else {
            continue;
        };
        let header = csv_fields(header_line.trim_start_matches('\u{feff}'));
        let column = |name: &str| {
            header
                .iter()
                .position(|field| field.trim().eq_ignore_ascii_case(name))
        };
        let Some(key_index) = column("key") else {
            continue;
        };
        let chinese = [column("chinese"), column("chinese_t")];
        for line in lines {
            let fields = csv_fields(line);
            let Some(key) = fields.get(key_index).map(|value| value.trim()) else {
                continue;
            };
            if key.is_empty() {
                continue;
            }
            // Some DLC title rows are empty or repeat an English placeholder.
            let value = chinese
                .iter()
                .flatten()
                .filter_map(|&index| fields.get(index))
                .map(|field| field.trim())
                .find(|value| has_chinese(value));
            if let Some(value) = value {
                rows.insert(key.to_ascii_lowercase(), value.to_string());
            }
        }
    }
    rows
}

fn aliases(value: &str) -> [String; 4] {
    let lower = value.trim().to_ascii_lowercase();
    let without_resource = lower
        .strip_prefix("resource_")
        .unwrap_or(&lower)
        .to_string();
    let without_item = lower.strip_prefix("item_").unwrap_or(&lower).to_string();
    let without_suffix = lower
        .strip_suffix("_resource")
        .or_else(|| lower.strip_suffix("_item"))
        .unwrap_or(&lower)
        .to_string();
    [lower, without_resource, without_item, without_suffix]
}

/// Resolve the resource title keys used by the game's localized CSV files.
/// The runtime name can come from either the resource `name` or its `build`
/// field, so both forms and their conservative aliases are indexed.
pub(crate) fn localized_names(root: Option<&Path>) -> HashMap<String, String> {
    static CACHE: OnceLock<Mutex<Option<(PathBuf, HashMap<String, String>)>>> = OnceLock::new();
    let Some(root) = root else {
        return HashMap::new();
    };
    let key = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    let mut guard = cache.lock().expect("localized catalog cache poisoned");
    if let Some((cached_root, names)) = guard.as_ref() {
        if cached_root == &key {
            return names.clone();
        }
    }
    let rows = load_localized_rows(root);
    let mut names = HashMap::new();
    let mut alternate = HashMap::<String, Option<String>>::new();
    let mut defined = std::collections::HashSet::new();
    for path in crate::equipment_resources::numbered_files(root, "craft_resources") {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok((_, text)) = crate::xml_copy::view(&bytes) else {
            continue;
        };
        let Ok(document) = roxmltree::Document::parse(&text) else {
            continue;
        };
        for node in document
            .descendants()
            .filter(|node| node.has_tag_name("resource"))
        {
            let Some(name) = node.attribute("name").map(str::trim) else {
                continue;
            };
            if name.is_empty() {
                continue;
            }
            let build = node.attribute("build").unwrap_or("").trim();
            let id = name.to_ascii_lowercase();
            defined.insert(id.clone());
            let raw_title = node.attribute("title").unwrap_or("").trim();
            let mut candidates = Vec::new();
            for value in [raw_title, &format!("%{name}T"), build] {
                let value = value.trim().trim_start_matches('%');
                if !value.is_empty() {
                    candidates.push(value.to_ascii_lowercase());
                }
            }
            if !build.is_empty() {
                candidates.push(format!("{}t", build.to_ascii_lowercase()));
            }
            let Some(title) = (!raw_title.starts_with('%') && has_chinese(raw_title))
                .then(|| raw_title.to_owned())
                .or_else(|| {
                    candidates
                        .iter()
                        .find_map(|candidate| rows.get(candidate))
                        .cloned()
                })
            else {
                continue;
            };
            names.insert(id.clone(), title.clone());
            for value in [name, build] {
                for alias in aliases(value) {
                    if !alias.is_empty() && alias != id {
                        alternate
                            .entry(alias)
                            .and_modify(|previous| {
                                if previous.as_ref() != Some(&title) {
                                    *previous = None;
                                }
                            })
                            .or_insert_with(|| Some(title.clone()));
                    }
                }
            }
        }
    }
    // A build target can be shared by unrelated items. Never overwrite a real ID.
    for (alias, title) in alternate {
        if let Some(title) = title.filter(|_| !defined.contains(&alias)) {
            names.insert(alias, title);
        }
    }
    *guard = Some((key, names.clone()));
    names
}

#[cfg(test)]
mod tests {
    use super::{csv_fields, localized_names};
    use std::fs;

    #[test]
    fn localized_names_resolves_resource_and_build_aliases() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("data")).unwrap();
        fs::create_dir_all(root.path().join("lang")).unwrap();
        fs::write(
            root.path().join("data/craft_resources.xml"),
            r#"<resources><resource name="runtime_name" build="build_name" title="%FriendlyT" application="mining"/></resources>"#,
        )
        .unwrap();
        fs::write(
            root.path().join("lang/craft_resources.csv"),
            "key;russian;english;polish;german;french;italian;spanish;japanese;korean;chinese;chinese_t\nFriendlyT;;;;;;;;;;中文名;繁中名\n",
        )
        .unwrap();
        let names = localized_names(Some(root.path()));
        assert_eq!(names.get("runtime_name"), Some(&"中文名".to_string()));
        assert_eq!(names.get("build_name"), Some(&"中文名".to_string()));
    }

    #[test]
    fn csv_fields_preserves_quoted_semicolons() {
        assert_eq!(csv_fields(r#"a;"b;c";d"#), vec!["a", "b;c", "d"]);
    }

    #[test]
    fn game_titles_beat_supplements_and_ambiguous_aliases_are_not_applied() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path();
        fs::create_dir_all(dir.join("data")).unwrap();
        fs::create_dir_all(dir.join("lang")).unwrap();
        fs::write(
            dir.join("data/craft_resources.xml"),
            r#"<root>
            <resource name="gate_main" title="%PortalT"/>
            <resource name="a" title="甲" build="gate_main"/>
            <resource name="b" title="乙" build="shared"/>
            <resource name="c" title="丙" build="shared"/>
            <resource name="growth_carrot" title="%CarrotT"/>
            <resource name="fishborn_statue_01" title="%StatueT"/>
        </root>"#,
        )
        .unwrap();
        fs::write(dir.join("lang/craft_resources.csv"),
            "\u{feff}key;chinese_t;chinese;english\nPortalT;門;世界大门;Gate\nCarrotT;;Carrot;Carrot\nStatueT;雕像;;Statue\n").unwrap();
        let mut config = serde_json::json!({});
        let names = crate::item_display_names_in(Some(dir), &config);
        assert_eq!(names["gate_main"], "世界大门");
        assert_eq!(names["growth_carrot"], "生长中的胡萝卜");
        assert_eq!(names["fishborn_statue_01"], "雕像");
        assert!(!names.contains_key("shared"));
        config["custom_translations"] = serde_json::json!({"Gate_Main":"我命名的门"});
        assert_eq!(
            crate::item_display_names_in(Some(dir), &config)["gate_main"],
            "我命名的门"
        );
    }

    #[test]
    fn supplement_keys_are_unique_and_have_chinese_labels() {
        let mut ids = std::collections::HashSet::new();
        for line in include_str!("data/item_labels_zh.txt")
            .lines()
            .chain(include_str!("data/recipe_labels_zh.txt").lines())
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
        {
            let (id, title) = line.split_once('=').unwrap();
            assert!(
                ids.insert(id) && !id.is_empty() && id == id.to_lowercase(),
                "{id}"
            );
            assert!(super::has_chinese(title), "{line}");
        }
    }
}
