//! Read-only node detail. Only reciprocal world links are prerequisites.
//! A definition contributes recipes only when all ordinary node IDs match
//! in the same columns and order. Position gaps need not be CSV row numbers.
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Rows<'a> = BTreeMap<(u64, u64), &'a Value>;
fn index<'a>(values: &'a [Value], column: &str, position: &str) -> Option<Rows<'a>> {
    let mut occupied = Rows::new();
    let mut ids = BTreeSet::new();
    for row in values {
        let key = row["id"].as_str()?.to_ascii_lowercase();
        let at = (row[column].as_u64()?, row[position].as_u64()?);
        if key.is_empty() || !ids.insert(key) || occupied.insert(at, row).is_some() {
            return None;
        }
    }
    Some(occupied)
}

fn sequence(rows: &Rows<'_>) -> Vec<(u64, String)> {
    rows.iter()
        .filter_map(|(&(col, _), r)| {
            let key = r["id"].as_str()?.to_ascii_lowercase();
            (!key.starts_with("library_")).then_some((col, key))
        })
        .collect()
}

fn matching<'a>(world: &Rows<'_>, catalog: &'a Value) -> Vec<&'a Value> {
    let expected = sequence(world);
    if expected.is_empty() {
        return Vec::new();
    }
    let all = catalog["trees"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    // A built-in definition must not fill holes in an installed mod's tree.
    let source = if all.iter().any(|t| t["source"] == "local") {
        "local"
    } else {
        "embedded"
    };
    all.iter()
        .filter(|t| t["source"] == source)
        .filter(|t| {
            t["nodes"]
                .as_array()
                .and_then(|r| index(r, "column", "row"))
                .is_some_and(|layout| sequence(&layout) == expected)
        })
        .collect()
}

/// The same file order, lane identity and ambiguity rule apply when a
/// technology edit chooses its associated recipes. A partial overlap can
/// never authorize toggling another mod's recipes.
pub(crate) fn recipe_bindings(rows: &[Value], catalog: &Value) -> crate::TechModel {
    let Some(layout) = index(rows, "group", "index") else {
        return Default::default();
    };
    let matches = matching(&layout, catalog);
    let [tree] = matches.as_slice() else {
        return Default::default();
    };
    tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|node| {
            let id = node["id"].as_str()?.to_lowercase();
            let recipes = node["recipes"]
                .as_array()?
                .iter()
                .map(|r| r["id"].as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()?;
            Some((id, recipes))
        })
        .collect()
}

/// Reuse the live view's exact layout check for a saved tree. An ambiguous
/// layout can be displayed but must never lend recipes to a proposed edit.
pub(crate) fn saved_links(rows: &[Value], catalog: &Value) -> Value {
    let Some(layout) = index(rows, "group", "position") else {
        return json!({"matches":0,"nodes":[]});
    };
    let trees = matching(&layout, catalog);
    if trees.len() != 1 {
        return json!({"matches":trees.len(),"nodes":[]});
    }
    let tree = trees[0];
    let nodes = tree["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| {
            n["id"]
                .as_str()
                .is_some_and(|s| !s.to_ascii_lowercase().starts_with("library_"))
        })
        .map(|n| json!({"id":n["id"],"level":n["level"],"recipes":n["recipes"]}))
        .collect::<Vec<_>>();
    json!({"matches":1,"source":tree["source"],"file":tree["file"],"nodes":nodes})
}

fn collect(live: &Value, catalog: &Value, key: &str) -> Result<Value, &'static str> {
    let key = key.trim().to_ascii_lowercase();
    if key.is_empty() {
        return Err("节点标识为空");
    }
    let rows = live["nodes"]
        .as_array()
        .filter(|rows| {
            live["ok"] == true
                && !rows.is_empty()
                && live["count"].as_u64() == Some(rows.len() as u64)
        })
        .ok_or("本局科技列表不完整，请刷新")?;
    let world = index(rows, "group", "index").ok_or("本局科技标识或位置重复，请刷新")?;
    let (&(group, pos), &node) = world
        .iter()
        .find(|(_, r)| {
            r["id"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(&key))
        })
        .ok_or("本局科技列表里找不到该节点")?;
    let known = live["graph_known"] == true;
    let related = |key: &str| -> Vec<Value> {
        if !known {
            return vec![];
        }
        node[key].as_array().into_iter().flatten().filter_map(|id| {
            let r = rows.iter().find(|r| r["id"] == *id)?;
            Some(json!({"id":r["id"],"title":r["title"],"state":r["state"],"group":r["group"],"index":r["index"]}))
        }).collect()
    };
    let trees = matching(&world, catalog);
    let library = key.starts_with("library_");
    let definition = if !library && trees.len() == 1 {
        trees[0]["nodes"].as_array().and_then(|ns| {
            ns.iter().find(|v| {
                v["id"]
                    .as_str()
                    .is_some_and(|s| s.eq_ignore_ascii_case(&key))
            })
        })
    } else {
        None
    };
    let source = if definition.is_some() {
        trees[0]["file"].as_str()
    } else {
        None
    };
    let recipes: Vec<_> = definition
        .and_then(|d| d["recipes"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_str())
        .collect();
    let scope = match (source, library, trees.len()) {
        (Some(file), _, _) => format!(
            "{} · 全部普通节点的列与顺序吻合 · {file}",
            if trees[0]["source"] == "local" {
                "本地科技定义"
            } else {
                "内嵌科技定义"
            }
        ),
        (_, true, _) => "图书馆节点 · 仅列本局记录".to_string(),
        (_, _, 0) => "未找到排列完全吻合的科技表，关联配方待核对".to_string(),
        (_, _, n) => format!("有 {n} 份科技表排列相同，关联配方待核对"),
    };
    let relation = if known {
        "前置与后续来自本局科技树"
    } else {
        "本局连线未读全"
    };
    Ok(json!({
        "ok":true,"state":"只读","scope":scope,"matching_trees":trees.len(),
        "node":{"id":node["id"],"key":key,"title":node["title"],
            "level":node.get("level").or_else(||definition.and_then(|d|d.get("level"))),
            "column":definition.and_then(|d|d.get("column")),
            "row":definition.and_then(|d|d.get("row")),
            "group":group,"index":pos,"runtime_state":node["state"],
            "definition_known":source.is_some(),"definition_file":source,
            "recipes":recipes,"relationship_status":relation,"graph_known":known},
        "prerequisites":related("parents"),"next_nodes":related("children")
    }))
}

pub(crate) fn inspect(live: &Value, catalog: &Value, key: &str) -> Value {
    collect(live, catalog, key)
        .unwrap_or_else(|error| json!({"ok":false,"state":"不可用","error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> (Value, Value) {
        let rows = json!([{"id":"L","index":1,"group":1,"state":0},{"id":"library_one","index":0,"group":0,"state":1},
            {"id":"B","index":4,"group":0,"state":0},{"id":"A","index":1,"group":0,"state":2}]);
        let good = json!({"source":"local","file":"mod.csv","nodes":[
            {"id":"A","column":0,"row":1,"recipes":[{"id":"torch"}]},
            {"id":"B","column":0,"row":2,"recipes":[]},
            {"id":"L","column":1,"row":1,"recipes":[]}]});
        let mut wrong = good.clone();
        wrong["file"] = json!("other.csv");
        wrong["nodes"][0]["row"] = json!(3);
        wrong["nodes"][0]["recipes"][0]["id"] = json!("other");
        (
            json!({"ok":true,"count":4,"nodes":rows}),
            json!({"trees":[wrong,good]}),
        )
    }

    #[test]
    fn editing_and_display_share_the_same_mod_recipe_binding() {
        let (world, mut catalog) = sample();
        let rows = world["nodes"].as_array().unwrap();
        assert_eq!(recipe_bindings(rows, &catalog)["a"], ["torch"]);
        let mut duplicate = catalog["trees"][1].clone();
        duplicate["nodes"][0]["recipes"][0]["id"] = json!("other");
        catalog["trees"].as_array_mut().unwrap().push(duplicate);
        assert!(recipe_bindings(rows, &catalog).is_empty());
        catalog["trees"].as_array_mut().unwrap().truncate(1);
        assert!(recipe_bindings(rows, &catalog).is_empty());
    }

    #[test]
    fn save_links_require_one_complete_non_library_layout() {
        let (live, mut catalog) = sample();
        let mut rows = live["nodes"].as_array().unwrap().clone();
        for r in &mut rows {
            r["position"] = r["index"].clone();
        }
        let links = saved_links(&rows, &catalog);
        assert_eq!(links["matches"], 1);
        assert_eq!(links["nodes"].as_array().unwrap().len(), 3);
        assert_eq!(links["nodes"][0]["recipes"][0]["id"], "torch");
        catalog["trees"][0] = catalog["trees"][1].clone();
        assert_eq!(
            saved_links(&rows, &catalog),
            json!({"matches":2,"nodes":[]})
        );
        rows.pop();
        assert_eq!(
            saved_links(&rows, &catalog),
            json!({"matches":0,"nodes":[]})
        );
    }

    #[test]
    fn same_ids_different_order_and_ambiguous_layouts_do_not_leak_recipes() {
        let (live, mut catalog) = sample();
        let detail = inspect(&live, &catalog, "a");
        assert_eq!(detail["node"]["definition_file"], "mod.csv");
        assert_eq!(detail["node"]["recipes"], json!(["torch"]));
        assert_eq!(detail["prerequisites"], json!([]));
        assert_eq!(detail["next_nodes"], json!([]));
        assert_eq!(detail["node"]["runtime_state"], 2);
        let entry = inspect(&live, &catalog, "library_one");
        assert_eq!(entry["ok"], true);
        assert_eq!(entry["node"]["definition_known"], false);
        assert_eq!(entry["next_nodes"], json!([]));
        assert_eq!(entry["prerequisites"], json!([]));
        catalog["trees"][0]["nodes"][0]["row"] = json!(0);
        let ambiguous = inspect(&live, &catalog, "A");
        assert_eq!(ambiguous["matching_trees"], 2);
        assert_eq!(ambiguous["node"]["recipes"], json!([]));
        assert_eq!(ambiguous["node"]["definition_known"], false);
        catalog["trees"][1]["source"] = json!("embedded");
        assert_eq!(
            inspect(&live, &catalog, "A")["node"]["definition_file"],
            "other.csv"
        );
        catalog["trees"][0]["nodes"][1]["column"] = json!(1);
        assert_eq!(inspect(&live, &catalog, "A")["matching_trees"], 0);
        catalog["trees"][0]["source"] = json!("embedded");
        assert_eq!(inspect(&live, &catalog, "A")["matching_trees"], 1);
    }

    #[test]
    fn missing_duplicate_or_moved_world_entries_are_not_guessed() {
        let (live, catalog) = sample();
        for missing in ["", "no_such_node_xyz"] {
            assert_eq!(inspect(&live, &catalog, missing)["ok"], false);
        }
        for (k, v) in [
            ("id", json!("a")),
            ("index", json!(1)),
            ("index", json!(-1)),
        ] {
            let mut bad = live.clone();
            bad["nodes"][2][k] = v;
            assert_eq!(inspect(&bad, &catalog, "A")["ok"], false);
        }
        let mut bad = live.clone();
        bad["count"] = json!(3);
        assert_eq!(inspect(&bad, &catalog, "A")["ok"], false);
        bad["nodes"].as_array_mut().unwrap().remove(0);
        assert_eq!(
            inspect(&bad, &catalog, "A")["node"]["definition_known"],
            false
        );
        let no_catalog = inspect(&live, &json!({}), "A");
        assert_eq!(no_catalog["ok"], true);
        assert_eq!(no_catalog["node"]["recipes"], json!([]));
    }

    #[test]
    fn match_every_configured_world_by_order_and_report_unresolved_definitions() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let root = std::path::Path::new(&data).parent().unwrap();
        let catalog = super::super::read(Some(root), &Default::default());
        let mut sources = BTreeMap::new();
        let mut checked = 0;
        for path in crate::save_map::paths(&crate::save_roots()) {
            let bytes = crate::save_map::stable_file(&path).unwrap();
            if crate::read_u32_at(&bytes, 4) != Some(crate::SAVE_VERSION) {
                continue;
            }
            let nodes = crate::save_table(&bytes, true)
                .unwrap()
                .into_iter()
                .map(|row| {
                    let (_, state, _, position, group, _) =
                        crate::save_tech_payload(&bytes, row.payload).unwrap();
                    json!({"id":row.id,"index":position,"group":group,"state":state})
                })
                .collect::<Vec<_>>();
            let world = index(&nodes, "group", "index").unwrap();
            let matches = matching(&world, &catalog);
            let file = if matches.len() == 1 {
                matches[0]["file"].as_str().unwrap()
            } else {
                "unresolved"
            };
            *sources.entry(file).or_insert(0usize) += 1;
            let live = json!({"ok":true,"nodes":nodes,"count":nodes.len()});
            for node in &nodes {
                let id = node["id"].as_str().unwrap();
                let result = inspect(&live, &catalog, id);
                assert_eq!(result["ok"], true);
                assert_eq!(result["node"]["runtime_state"], node["state"]);
                assert_eq!(
                    result["node"]["definition_known"],
                    matches.len() == 1 && !id.starts_with("library_")
                );
                for side in ["prerequisites", "next_nodes"] {
                    for other in result[side].as_array().unwrap() {
                        assert_eq!(other["group"], node["group"]);
                        assert_eq!(
                            other["index"].as_u64() < node["index"].as_u64(),
                            side == "prerequisites"
                        );
                    }
                }
                checked += 1;
            }
        }
        assert!(checked > 0);
        eprintln!("technology detail: {checked} nodes, trees {sources:?}");
    }
}
