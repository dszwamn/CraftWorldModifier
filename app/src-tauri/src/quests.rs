//! Local quest definitions. File order and IDs do not imply save progress.
use roxmltree::{Document, Node};
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

fn files_in(dir: &Path, depth: usize, out: &mut Vec<PathBuf>, errors: &mut Vec<String>) {
    let entries = match fs::read_dir(dir) {
        Ok(v) => v,
        Err(e) => {
            errors.push(format!("{}：{e}", dir.display()));
            return;
        }
    };
    for entry in entries {
        let file = match entry.and_then(|e| Ok((e.path(), e.file_type()?))) {
            Ok(v) => v,
            Err(e) => {
                errors.push(e.to_string());
                continue;
            }
        };
        let (path, kind) = file;
        if kind.is_dir() && depth > 0 {
            files_in(&path, depth - 1, out, errors);
        } else if kind.is_file()
            && path
                .file_name()
                .is_some_and(|s| s.eq_ignore_ascii_case("quests.xml"))
        {
            out.push(path);
        }
    }
}

fn attributes(node: Node<'_, '_>) -> Value {
    Value::Object(
        node.attributes()
            .map(|a| (a.name().into(), Value::from(a.value())))
            .collect(),
    )
}

fn parse(
    path: &Path,
    source: &str,
    titles: &HashMap<String, String>,
) -> Result<Vec<Value>, String> {
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let doc = Document::parse(&raw).map_err(|e| e.to_string())?;
    let mut rows = vec![];
    let label = |key: &str, fallback: &str| {
        let key = key.trim();
        if key.is_empty() {
            return fallback.to_owned();
        }
        titles
            .get(&key.trim_start_matches('%').to_lowercase())
            .cloned()
            .unwrap_or_else(|| {
                if key.starts_with('%') {
                    fallback.to_owned()
                } else {
                    key.to_owned()
                }
            })
    };
    for q in doc.descendants().filter(|q| q.has_tag_name("quest")) {
        let id = q.attribute("name").unwrap_or("").trim();
        if id.is_empty() {
            continue;
        }
        let title = q.attribute("title").unwrap_or("");
        let desc = q.attribute("desc").unwrap_or("");
        let rewards: Vec<_> = q
            .children()
            .filter(|n| n.has_tag_name("awards"))
            .map(attributes)
            .collect();
        let requirements: Vec<_> = q
            .children()
            .filter(|n| n.has_tag_name("require"))
            .flat_map(|n| n.children().filter(Node::is_element))
            .map(|n| json!({"type":n.tag_name().name(),"attributes":attributes(n)}))
            .collect();
        rows.push(json!({
            "id":id,"title":label(title,id),"title_key":title,
            "description":label(desc,""), "description_key":desc,
            "tech":q.attribute("tech").unwrap_or(""),"source":source,
            "requirements":requirements,"rewards":rewards
        }));
    }
    Ok(rows)
}

pub(super) fn catalog(root: Option<&Path>) -> Value {
    let mut definitions = vec![];
    let mut errors = vec![];
    let mut count = 0;
    if let Some(root) = root {
        let mut files = vec![];
        let mods = root.join("mods");
        if mods.is_dir() {
            let disabled = crate::mod_sources::disabled(&mods);
            files_in(&mods, 4, &mut files, &mut errors);
            files.retain(|path| {
                path.strip_prefix(&mods)
                    .ok()
                    .and_then(|p| p.iter().next())
                    .is_some_and(|name| !disabled.contains(&name.to_string_lossy().to_lowercase()))
            });
        }
        files.sort();
        let base = root.join("data/quests.xml");
        if base.is_file() {
            files.insert(0, base.clone());
        }
        let titles = super::locale_titles_in(Some(root), "quests.csv");
        for path in files {
            let mut labels = titles.clone();
            let source = if path == base {
                "本体".to_string()
            } else {
                let rel = path.strip_prefix(&mods).unwrap_or(&path);
                if let Some(dir) = rel.ancestors().nth(2).filter(|p| !p.as_os_str().is_empty()) {
                    labels.extend(super::read_locale_file(
                        &mods.join(dir).join("lang/quests.csv"),
                    ));
                }
                format!(
                    "Mod · {}",
                    rel.parent()
                        .unwrap_or(rel)
                        .to_string_lossy()
                        .replace('\\', "/")
                        .trim_end_matches("/data")
                )
            };
            match parse(&path, &source, &labels) {
                Ok(rows) => {
                    count += 1;
                    definitions.extend(rows);
                }
                Err(error) => errors.push(format!(
                    "{}：{error}",
                    path.strip_prefix(root).unwrap_or(&path).display()
                )),
            }
        }
        if count == 0 && errors.is_empty() {
            errors.push("所选目录没有 quests.xml".to_string());
        }
    } else {
        errors.push("找不到游戏目录，请先在本地数据中选择目录".to_string());
    }
    let unique = definitions
        .iter()
        .filter_map(|r| r["id"].as_str())
        .map(str::to_lowercase)
        .collect::<HashSet<_>>()
        .len();
    json!({
        "verification":"未验证","state":"未读取当前存档的任务阶段与完成状态",
        "game_root":root,"file_count":count,"definition_count":definitions.len(),"unique_count":unique,
        "definitions":definitions,"errors":errors,
        "reason":"仅展示本地任务定义，无法据此判断本局是否已激活、已完成或已获得奖励。"
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn temp(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "ctw-quests-{}-{}-{name}",
            std::process::id(),
            crate::now_ms()
        ));
        fs::create_dir(&path).unwrap();
        path
    }
    #[test]
    fn distinguishes_sources_comments_and_errors() {
        let root = temp("mixed");
        let m = root.join("mods/雨季");
        for dir in [&root, &m] {
            fs::create_dir_all(dir.join("data")).unwrap();
            fs::create_dir_all(dir.join("lang")).unwrap();
            fs::write(dir.join("data/quests.xml"),r#"<root><!-- <quest name="comment"/> -->
                <quest name="same" title="%title" desc="A &amp; B"/>
                <quest name="tree"><require><!-- <fake/> --><dig_property prop="wood" count="3"/></require>
                <!--<awards exp="99999999"/>--><awards exp="7"/></quest></root>"#).unwrap();
        }
        fs::write(
            root.join("lang/quests.csv"),
            "header\ntitle;;Tree;;;;;;;;砍树",
        )
        .unwrap();
        fs::write(m.join("lang/quests.csv"), "header\ntitle;;Rain;;;;;;;;雨季").unwrap();
        fs::create_dir_all(root.join("mods/broken/data")).unwrap();
        fs::write(root.join("mods/broken/data/quests.xml"), "<invalid>").unwrap();
        let data = catalog(Some(&root));
        assert_eq!(data["definition_count"], 4);
        assert_eq!(data["unique_count"], 2);
        assert_eq!(data["file_count"], 2);
        let rows = &data["definitions"];
        assert_eq!(rows[0]["title"], "砍树");
        assert_eq!(rows[0]["description"], "A & B");
        assert_eq!(rows[0]["rewards"], json!([]));
        assert_eq!(rows[1]["rewards"], json!([{"exp":"7"}]));
        assert_eq!(
            rows[1]["requirements"],
            json!([{"type":"dig_property","attributes":{"prop":"wood","count":"3"}}])
        );
        assert_eq!(rows[2]["title"], "雨季");
        assert_eq!(rows[2]["source"], "Mod · 雨季");
        assert!(data["errors"][0].as_str().unwrap().contains("broken"));
        fs::remove_file(root.join("data/quests.xml")).unwrap();
        assert_eq!(
            catalog(Some(&root))["definitions"][0]["source"],
            "Mod · 雨季"
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn no_silent_truncation_or_missing_source() {
        let root = temp("long");
        assert!(catalog(None)["errors"][0].is_string());
        assert!(catalog(Some(&root))["errors"][0].is_string());
        fs::create_dir(root.join("data")).unwrap();
        let rows = (0..101)
            .map(|n| format!("<quest name='task-{n}'/>"))
            .collect::<String>();
        fs::write(root.join("data/quests.xml"), format!("<root>{rows}</root>")).unwrap();
        assert_eq!(catalog(Some(&root))["definitions"][100]["id"], "task-100");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn configured_installation() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let report = catalog(Path::new(&data).parent());
        assert_eq!(report["errors"], json!([]));
        let rows = report["definitions"].as_array().unwrap();
        let tree = rows
            .iter()
            .find(|r| r["source"] == "本体" && r["id"] == "cut_tree")
            .unwrap();
        assert_eq!(tree["title"], "砍一棵树");
        assert_eq!(tree["requirements"][0]["attributes"]["prop"], "tree");
        assert_eq!(tree["rewards"], json!([]));
        let portal = rows.iter().find(|r| r["id"] == "repair_portal").unwrap();
        assert_eq!(portal["rewards"][0]["resources"], "money-30");
        eprintln!(
            "real quests: {} rows / {} translated / {} conditions / {} rewards",
            rows.len(),
            rows.iter().filter(|q| q["title"] != q["id"]).count(),
            rows.iter()
                .map(|r| r["requirements"].as_array().unwrap().len())
                .sum::<usize>(),
            rows.iter()
                .map(|r| r["rewards"].as_array().unwrap().len())
                .sum::<usize>()
        );
    }
}
