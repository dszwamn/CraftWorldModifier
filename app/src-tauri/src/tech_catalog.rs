//! File definitions never contain runtime progress or unlock state.
pub(crate) mod detail;
pub(crate) mod graph;
pub(crate) mod live;
use super::{embedded_catalogs, parse_tech_file, parse_tech_text, tech_tree_files_in, TechNodeDef};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

pub(super) fn embedded_title(id: &str) -> &str {
    embedded_catalogs()["tech_titles"]
        .get(id.to_ascii_lowercase())
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or(id)
}

fn tree(
    source: &str,
    file: &str,
    defs: Vec<TechNodeDef>,
    labels: &HashMap<String, String>,
    item_labels: &HashMap<String, String>,
) -> Option<Value> {
    if defs.is_empty() {
        return None;
    }
    let mut nodes = Vec::new();
    let mut seen = HashSet::new();
    let links = graph::file_links(&defs);
    for (d, (parents, children)) in defs.iter().zip(links) {
        if !seen.insert((d.row, d.column)) {
            return None;
        }
        let title = labels
            .get(&d.id.to_ascii_lowercase())
            .map(String::as_str)
            .unwrap_or_else(|| embedded_title(&d.id));
        let recipes: Vec<_> = d
            .recipes
            .iter()
            .map(|id| {
                json!({
                    "id":id, "title":item_labels.get(&id.to_ascii_lowercase()).unwrap_or(id)
                })
            })
            .collect();
        nodes.push(json!({"id":d.id,"title":title,"column":d.column,"row":d.row,"level":d.level,"recipes":recipes,"parents":parents,"children":children}));
    }
    Some(json!({"source":source,"file":file,"nodes":nodes}))
}

pub(super) fn read(root: Option<&Path>, labels: &HashMap<String, String>) -> Value {
    let mut trees = Vec::new();
    let item_labels = super::item_display_names_in(root, &super::read_config());
    if let Some(base) = root {
        for file in tech_tree_files_in(base) {
            let Ok(relative) = file.strip_prefix(base) else {
                continue;
            };
            let label = relative.to_string_lossy().replace('\\', "/");
            let mut titles = labels.clone();
            if relative.starts_with("mods") {
                let Some(owner) = file.parent().and_then(Path::parent) else {
                    continue;
                };
                titles.extend(super::read_locale_file(&owner.join("lang/tech_locale.csv")));
            }
            if let Some(row) = tree("local", &label, parse_tech_file(&file), &titles, &item_labels) {
                trees.push(row);
            }
        }
    }
    if let Some(embedded) = embedded_catalogs()["tech_trees"].as_object() {
        for (name, text) in embedded {
            if let Some(row) = text
                .as_str()
                .and_then(|t| tree("embedded", name, parse_tech_text(t), &HashMap::new(), &item_labels))
            {
                trees.push(row);
            }
        }
    }
    json!({"ok":!trees.is_empty(),"trees":trees})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn definitions_are_searchable_without_game_or_save() {
        let data = read(None, &HashMap::new());
        let trees = data["trees"].as_array().unwrap();
        assert_eq!(trees.len(), 6);
        assert!(trees.iter().all(|t| t["source"] == "embedded"));
        let base = trees
            .iter()
            .find(|t| t["file"] == "default_techtree.csv")
            .unwrap();
        let node = &base["nodes"][0];
        assert_eq!(node["id"], "basic_timber_works");
        assert_ne!(node["title"], node["id"]);
        assert_eq!(node["level"], 2);
        assert!(node.get("state").is_none() && node.get("progress").is_none());
        assert!(node["recipes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == "ladder" && r["title"] != "ladder"));
        assert_eq!(embedded_title("unknown_tech_id"), "unknown_tech_id");
    }
    #[test]
    fn local_and_mod_names_do_not_shadow_one_another() {
        let temp = tempfile::tempdir().unwrap();
        for (dir, recipe) in [
            ("data", "ladder"),
            ("mods/a/data", "chair"),
            ("mods/b/data", "table"),
        ] {
            let path = temp.path().join(dir);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join("default_techtree.csv"), format!("|same,{recipe}")).unwrap();
        }
        let lang = temp.path().join("mods/a/lang");
        std::fs::create_dir_all(&lang).unwrap();
        std::fs::write(lang.join("tech_locale.csv"), "key;russian;english;polish;german;french;italian;spanish;japanese;korean;chinese\nsame;;mod;;;;;;;;本地同名").unwrap();
        let data = read(
            Some(temp.path()),
            &HashMap::from([("same".into(), "同名".into())]),
        );
        let trees = data["trees"].as_array().unwrap();
        assert_eq!(trees.len(), 9);
        for (index, expected) in ["ladder", "chair", "table"].iter().enumerate() {
            let node = &trees[index]["nodes"][0];
            assert_eq!(node["title"], if index == 1 { "本地同名" } else { "同名" });
            assert_eq!(node["recipes"][0]["id"], *expected);
            assert!(!trees[index]["file"].as_str().unwrap().contains(':'));
        }
        assert_eq!(trees[1]["file"], "mods/a/data/default_techtree.csv");
    }
    #[test]
    fn configured_game_files_are_read_only() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let root = Path::new(&data).parent().unwrap();
        let data = read(Some(root), &super::super::locale_titles("tech_locale.csv"));
        let trees = data["trees"].as_array().unwrap();
        let local: Vec<_> = trees.iter().filter(|t| t["source"] == "local").collect();
        assert_eq!(local.len(), tech_tree_files_in(root).len());
        assert!(!local.is_empty());
        let nodes: Vec<_> = local
            .iter()
            .flat_map(|t| t["nodes"].as_array().unwrap())
            .collect();
        let translated = nodes.iter().filter(|n| n["title"] != n["id"]).count();
        let recipes = nodes
            .iter()
            .map(|n| n["recipes"].as_array().unwrap().len())
            .sum::<usize>();
        eprintln!(
            "real tech: {} trees, {} nodes, {} localized, {} recipe links",
            local.len(),
            nodes.len(),
            translated,
            recipes
        );
        assert!(translated > 0 && recipes > 0);
        if std::env::var_os("CTW_UI_FIXTURES").is_some() {
            println!("CTW_TECH={data}");
        }
    }
}
