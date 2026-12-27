//! Read the journal from an explicitly selected save. Save membership and
//! observed counts are separate from XML definitions and live game state.
use crate::{
    item_display_names, local_data, quests,
    save_map::{checked_bytes, grid_file},
    save_snapshots::{digest, plain},
    tech_catalog,
};
use ctw_structure::quest_log::{self, Entry, Journal};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;
mod alignment;

pub(super) fn technology(row: &Entry) -> Option<&str> {
    if row.requirements.len() != 1 || row.requirements[0].kind != "technology" {
        return None;
    }
    let name = row.title_key.strip_prefix("%ExploreTechnologyTitle,#")?;
    let suffix = row.id.strip_prefix(name)?.strip_prefix('_')?;
    suffix.parse::<i32>().ok()?;
    Some(name)
}
fn definitions(catalog: &Value) -> BTreeMap<&str, Vec<&Value>> {
    let mut out = BTreeMap::new();
    for d in catalog["definitions"].as_array().into_iter().flatten() {
        if let Some(id) = d["id"].as_str() {
            out.entry(id).or_insert_with(Vec::new).push(d)
        }
    }
    out
}
fn match_entry(row: &Entry, defs: &[&Value]) -> bool {
    let [d] = defs else { return false };
    let Some(req) = d["requirements"].as_array() else {
        return false;
    };
    if row.listed
        && (d["title_key"] != row.title_key || d["description_key"] != row.description_key)
    {
        return false;
    }
    req.len() == row.requirements.len()
        && req.iter().zip(&row.requirements).all(|(a, b)| {
            if a["type"] != b.kind || b.kind == "unknown" {
                return false;
            }
            let goal = ["count", "area", "series"]
                .iter()
                .find_map(|&key| a["attributes"][key].as_str());
            goal.is_none_or(|n| n.parse::<u32>().ok().is_some_and(|n| Some(n) == b.goal))
        })
}

/// Only label targets from a unique definition with the same conditions.
/// The creature list describes the task. It is not a global code/name map.
fn definition_targets(
    d: &Value,
    names: &std::collections::HashMap<String, String>,
) -> Vec<Value> {
    let mut out = Vec::new();
    for (index, r) in d["requirements"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        for key in ["creatures", "resources", "block", "prop", "class", "device"] {
            let Some(raw) = r["attributes"][key].as_str() else {
                continue;
            };
            if raw.len() > 4096 {
                continue;
            }
            let mut seen = BTreeSet::new();
            let mut items = Vec::new();
            for id in raw.split(',').map(str::trim).filter(|x| !x.is_empty()) {
                let normalized = id.to_ascii_lowercase();
                if !seen.insert(normalized.clone()) {
                    continue;
                }
                let title = match (key, normalized.as_str()) {
                    ("creatures", "skeleton") => "骷髅",
                    ("creatures", "animal") => "动物",
                    ("prop", "tree") => "树木",
                    ("prop", "comfort") => "舒适度",
                    ("class", "helmet") => "头盔",
                    ("class", "cloth") => "衣物",
                    ("class", "boots") => "靴子",
                    ("block" | "resources" | "device", _) => {
                        names.get(&normalized).map(String::as_str).unwrap_or(id)
                    }
                    _ => id,
                };
                items.push(json!({"id":id,"title":title}));
            }
            if !items.is_empty() && items.len() <= 128 {
                out.push(
                    json!({"index":index,"kind":r["type"],"field":key,"items":items,
                    "include_parents":r["attributes"]["include_parents"]=="true"}),
                );
            }
        }
    }
    out
}
fn progress(row: &Entry) -> String {
    let mut lines = Vec::new();
    for req in &row.requirements {
        if let (Some(current), Some(goal)) = (req.current, req.goal) {
            lines.push(format!("{current} / {goal}"))
        } else if let (Some(points), Some(goal)) = (req.points, req.goal) {
            lines.push(format!("记录 {points} 个坐标，连续目标 {goal}"))
        }
    }
    lines.join(" · ")
}
pub(super) fn summary(journal: &Journal, catalog: &Value) -> Value {
    let defs = definitions(catalog);
    let names = item_display_names(&crate::read_config());
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    let mut known = 0;
    let mut tech_count = 0;
    let mut conflicts = 0;
    for row in &journal.records {
        let id = &row.id;
        seen.insert(id.as_str());
        let candidates = defs.get(id.as_str()).map(Vec::as_slice).unwrap_or_default();
        let (source, title, description, tech) = if let Some(tech) = technology(row) {
            tech_count += 1;
            (
                "technology",
                format!("研究 · {}", tech_catalog::embedded_title(tech)),
                "",
                tech,
            )
        } else if match_entry(row, candidates) {
            known += 1;
            let d = candidates[0];
            (
                "matched",
                d["title"].as_str().unwrap_or(id).to_owned(),
                d["description"].as_str().unwrap_or(""),
                d["tech"].as_str().unwrap_or(""),
            )
        } else if candidates.is_empty() {
            ("unmapped", id.to_string(), "", "")
        } else {
            conflicts += 1;
            ("conflict", id.to_string(), "", "")
        };
        let rewards:Vec<_>=row.rewards.iter().map(|(id,n)|json!({"id":id,"name":names.get(&id.to_ascii_lowercase()).unwrap_or(id),"count":n})).collect();
        let definition = if source == "matched" {
            let d = candidates[0];
            json!({"source":d["source"],"targets":definition_targets(d, &names)})
        } else {
            Value::Null
        };
        rows.push(json!({"id":id,"title":title,"description":description,"tech":tech,"source":source,"definition":definition,
             "listed":row.listed,"position":row.position,"requirements":row.requirements,"progress":progress(row),
             "experience":row.experience,"rewards":rewards}))
    }
    rows.sort_by_key(|row| row["position"].as_u64().unwrap_or(u64::MAX));
    let missing = defs
        .iter()
        .filter(|(k, _)| !seen.contains(**k))
        .map(|(id, group)| {
            let name = if group.len() == 1 {
                group[0]["title"].as_str().unwrap_or(id)
            } else {
                id
            };
            json!({"id":id,"title":name,"sources":group.len()})
        })
        .collect::<Vec<_>>();
    json!({"count":rows.len(),"listed":journal.listed,"known":known,"technology":tech_count,"conflicts":conflicts,
        "rows":rows,"missing":missing,"catalog_errors":catalog["errors"],"definitions":defs.len()})
}

fn state(row: Option<&&Entry>) -> Value {
    match row {
        Some(r) => {
            json!({"listed":r.listed,"position":r.position,"progress":progress(r),"xp":r.experience,"rewards":r.rewards,"requirements":r.requirements})
        }
        None => Value::Null,
    }
}
pub(super) fn compare(before: &Journal, after: &Journal) -> Value {
    fn index(journal: &Journal) -> BTreeMap<String, &Entry> {
        journal.records.iter().map(|x| (x.id.clone(), x)).collect()
    }
    let old = index(before);
    let new = index(after);
    let keys = old.keys().chain(new.keys()).collect::<BTreeSet<_>>();
    let mut rows = Vec::new();
    for id in keys {
        let (left, right) = (state(old.get(id)), state(new.get(id)));
        if left == right {
            continue;
        }
        rows.push(json!({"id":id,"before":left,"after":right}))
    }
    json!({"ok":true,"changes":rows,"before":before.listed,"after":after.listed})
}
pub(super) fn compare_files(before: &[u8], after: &[u8]) -> Result<Value> {
    let left = quest_log::parse(before)?;
    let right = quest_log::parse(after)?;
    Ok(compare(&left, &right))
}
/// A dynamic task must agree on its generated ID, localization key and
/// (position, group) pair before we show any research state. In some real
/// journals the numeric pair points at a *different* node with a valid ID.
#[derive(Default, Debug, PartialEq)]
pub(super) struct Research {
    entries: BTreeMap<[u32; 2], (String, u32, f32)>,
}
impl Research {
    pub(super) fn read(raw: &[u8]) -> Result<Self> {
        let mut nodes = Vec::new();
        for row in crate::save_table(raw, true)? {
            let (progress, state, _, position, group, _) =
                crate::save_tech_payload(raw, row.payload).ok_or("科技字段无法解析")?;
            nodes.push((
                [position, group],
                row.id.to_ascii_lowercase(),
                state,
                progress,
            ));
        }
        Self::from_nodes(nodes)
    }
    pub(super) fn from_nodes(nodes: Vec<([u32; 2], String, u32, f32)>) -> Result<Self> {
        let mut this = Self::default();
        let mut ids = BTreeSet::new();
        for ([position, group], id, state, progress) in nodes {
            let id = id.to_ascii_lowercase();
            if id.is_empty()
                || !ids.insert(id.clone())
                || this
                    .entries
                    .insert([position, group], (id, state, progress))
                    .is_some()
            {
                return Err("科技标识或位置重复".into());
            }
        }
        Ok(this)
    }
    pub(super) fn lookup(table: Option<&Self>, id: &str, position: Option<[u32; 2]>) -> Value {
        let Some(key) = position else {
            return json!({"status":"unknown"});
        };
        let Some(index) = table else {
            return json!({"status":"unavailable"});
        };
        let where_named = || {
            index
                .entries
                .iter()
                .find(|(_, row)| row.0.eq_ignore_ascii_case(id))
                .map(|(at, _)| *at)
        };
        let Some((actual, state, value)) = index.entries.get(&key) else {
            return json!({"status":"missing","named_position":where_named()});
        };
        if !id.eq_ignore_ascii_case(actual) {
            return json!({"status":"mismatch","other":actual,"named_position":where_named()});
        }
        let valid = match state {
            0 => *value == 0.0,
            1 => (0.0..1.0).contains(value),
            2 => *value == 1.0,
            _ => false,
        };
        if !valid {
            return json!({"status":"invalid"});
        }
        json!({"status":"matched","id":id,"state":state,"progress":value})
    }
}

fn add_evidence(log: &mut Value, raw: &[u8], journal: &Journal) {
    let table = if journal.records.iter().any(|r| technology(r).is_some()) {
        Research::read(raw).ok()
    } else {
        None
    };
    add_research(log, table.as_ref(), journal);
}

pub(super) fn add_research(log: &mut Value, table: Option<&Research>, journal: &Journal) {
    let source = journal
        .records
        .iter()
        .map(|r| (r.id.as_str(), r))
        .collect::<BTreeMap<_, _>>();
    let (mut linked, mut unresolved, mut kills, mut tunnels) = (0, 0, 0, 0);
    let matched_layout = std::cell::OnceCell::new();
    for item in log["rows"].as_array_mut().into_iter().flatten() {
        let Some(row) = item["id"].as_str().and_then(|id| source.get(id)) else {
            continue;
        };
        if let Some(tech) = technology(row) {
            let position = row.requirements[0].research;
            let mut info = Research::lookup(table, tech, position);
            if info["status"] == "matched" {
                linked += 1;
            } else {
                unresolved += 1;
                if info["status"] == "mismatch" && info["named_position"].is_array() {
                    if let (Some(table), Some(key)) = (table, position) {
                        if let Some(layout) = matched_layout.get_or_init(|| alignment::local(table))
                        {
                            if let Some(proof) = layout.explain(table, journal, tech, key) {
                                info["alignment"] = proof;
                            }
                        }
                    }
                }
            }
            item["research"] = info;
        }
        for r in &row.requirements {
            kills += usize::from(r.kind == "kill");
            tunnels += usize::from(r.tunnel.is_some());
        }
    }
    log["evidence"] =
        json!({"linked":linked,"unresolved":unresolved,"kills":kills,"tunnels":tunnels});
}

fn matched_backup(path: &Path, raw: &[u8], selected: &Journal) -> Result<Value> {
    let mut name = path.as_os_str().to_owned();
    name.push(".bak");
    let path = PathBuf::from(name);
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Err("同目录没有对应的 .bak".into());
    }
    plain(&path, false)?;
    let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
    let read = || checked_bytes(&path, meta.len(), crate::file_modified_ms(&meta));
    let bytes = read()?;
    let before = quest_log::parse(&bytes)?;
    if raw.get(4..8) != bytes.get(4..8) {
        return Err("备份与所选存档的世界编号不同".into());
    }
    let mut result = compare(&before, selected);
    result["sha256"] = json!(digest(&bytes));
    result["fields"] = crate::world_activity::fields::from_save(&bytes);
    if read()? != bytes {
        return Err("读取期间备份内容已变化，请重新核对".into());
    }
    Ok(result)
}

fn inspect(
    roots: &[PathBuf],
    profile: &str,
    slot: &str,
    file: &str,
    size: u64,
    modified_ms: u64,
    catalog: &Value,
) -> Result<Value> {
    let path = grid_file(roots, profile, slot, file)?;
    let read = || checked_bytes(&path, size, modified_ms);
    let bytes = read()?;
    let journal = quest_log::parse(&bytes)?;
    let mut log = summary(&journal, catalog);
    add_evidence(&mut log, &bytes, &journal);
    let fields = crate::world_activity::fields::from_save(&bytes);
    let backup = matched_backup(&path, &bytes, &journal)
        .unwrap_or_else(|error| json!({"ok":false,"error":error}));
    if bytes != read()? {
        return Err("读取期间存档已发生变化，请刷新".into());
    }
    Ok(
        json!({"ok":true,"read_only":true,"live":false,"profile":profile,"slot":slot,"file":file,
       "size":size,"modified_ms":modified_ms,"sha256":digest(&bytes),"journal":log,"backup":backup,"fields":fields}),
    )
}
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_save_quest_log(
    profile: String,
    slot: String,
    file: String,
    size: u64,
    modified_ms: u64,
) -> Value {
    let root = local_data::file_root();
    let definitions = quests::catalog(root.as_deref());
    inspect(
        &super::save_roots(),
        &profile,
        &slot,
        &file,
        size,
        modified_ms,
        &definitions,
    )
    .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"live":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    pub(super) fn sample() -> Entry {
        Entry {
            id: "cut_tree".into(),
            listed: true,
            position: Some(1),
            title_key: "%CutthetreeT".into(),
            description_key: "%CutthetreeD".into(),
            experience: 10,
            rewards: vec![],
            requirements: vec![quest_log::Requirement {
                kind: "dig_property",
                current: Some(0),
                goal: Some(1),
                points: None,
                targets: Vec::new(),
                research: None,
                tunnel: None,
            }],
        }
    }
    fn log(records: Vec<Entry>) -> Journal {
        let listed = records.iter().filter(|r| r.listed).count();
        Journal { records, listed }
    }
    #[test]
    fn separate_absent_and_zero_and_never_infer_completion() {
        let before = sample();
        let mut changed = before.clone();
        changed.listed = false;
        changed.position = None;
        let mut new = before.clone();
        new.id = "new".into();
        new.position = Some(1);
        let mut gone = before.clone();
        gone.id = "gone".into();
        let delta = compare(&log(vec![before, gone]), &log(vec![changed, new]));
        let rows = delta["changes"].as_array().unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["before"]["progress"], "0 / 1");
        assert_eq!(rows[0]["after"]["listed"], false);
        assert!(rows[1]["after"].is_null() && rows[2]["before"].is_null());
        assert!(!delta.to_string().contains("completed"));
    }
    #[test]
    fn reordering_the_same_two_tasks_is_a_visible_change() {
        let a = sample();
        let mut b = a.clone();
        b.id = "second".into();
        b.position = Some(2);
        let original = log(vec![a.clone(), b.clone()]);
        let mut moved = a;
        moved.position = Some(2);
        b.position = Some(1);
        let new = log(vec![b, moved]);
        let diff = compare(&original, &new);
        let changes = diff["changes"].as_array().unwrap();
        assert_eq!(changes.len(), 2);
        for row in changes {
            assert_ne!(row["before"]["position"], row["after"]["position"]);
            assert_eq!(row["before"]["listed"], row["after"]["listed"]);
        }
        assert_eq!(compare(&new, &new)["changes"], json!([]));
    }

    #[test]
    fn only_use_the_single_definition_with_the_same_semantics() {
        let row = sample();
        let definition = json!({"id":row.id,"title":"伐树","title_key":row.title_key,"description_key":row.description_key,
           "requirements":[{"type":"dig_property","attributes":{"count":"1"}}]});
        let mut bad = definition.clone();
        bad["requirements"][0]["attributes"]["count"] = json!("2");
        assert!(!match_entry(&row, &[&bad]));
        assert!(match_entry(&row, &[&definition]));
        assert!(!match_entry(&row, &[&definition, &definition]));
        let result = summary(
            &log(vec![row]),
            &json!({"definitions":[definition,bad,{"id":"missing","title":"其他"}]}),
        );
        assert_eq!(result["rows"][0]["source"], "conflict");
        assert_eq!(result["rows"][0]["title"], "cut_tree");
        assert_eq!(result["missing"][0]["id"], "missing");
    }

    #[test]
    fn definition_targets_do_not_assign_creature_codes_or_change_backup_differences() {
        let mut row = sample();
        row.requirements[0].kind = "kill";
        row.requirements[0].targets = vec![35850];
        let d = json!({"id":row.id,"title_key":row.title_key,"description_key":row.description_key,
            "source":"test","requirements":[{"type":"kill","attributes":{"count":"1","creatures":"animal, skeleton, Animal"}}]});
        let log = log(vec![row]);
        let result = summary(&log, &json!({"definitions":[d]}));
        let data = &result["rows"][0];
        assert_eq!(data["definition"]["source"], "test");
        assert_eq!(
            data["definition"]["targets"][0]["items"],
            json!([{"id":"animal","title":"动物"},{"id":"skeleton","title":"骷髅"}])
        );
        assert_eq!(data["requirements"][0]["targets"], json!([35850]));
        assert_eq!(compare(&log, &log)["changes"], json!([]));
        let ambiguous = summary(&log, &json!({"definitions":[d,d]}));
        assert!(ambiguous["rows"][0]["definition"].is_null());
        assert!(summary(&log, &json!({}))["rows"][0]["definition"].is_null());
        let names = std::collections::HashMap::new();
        let records = definition_targets(&json!({"requirements":[
            {"type":"dig_tunnel","attributes":{"block":"rock,missing","include_parents":"true"}},
            {"type":"collect","attributes":{"resources":"fish"}},
            {"type":"build_block","attributes":{"prop":"comfort"}}]}), &names);
        assert_eq!(records.len(), 3);
        assert_eq!(records[0]["include_parents"], true);
        assert_eq!(records[1]["index"], 1);
        assert_eq!(records[2]["items"][0]["title"], "舒适度");
    }
    #[test]
    fn a_valid_index_never_attributes_another_nodes_progress_to_this_task() {
        let table = Research {
            entries: [
                ([0, 2], ("library_mana".into(), 1, 0.56)),
                ([1, 2], ("basic_illuminating".into(), 1, 0.125)),
                ([2, 2], ("invalid".into(), 2, 0.01)),
            ]
            .into(),
        };
        let id = "basic_illuminating";
        assert_eq!(
            Research::lookup(Some(&table), id, Some([1, 2])),
            json!({"status":"matched","id":id,"state":1,"progress":0.125})
        );
        assert_eq!(
            Research::lookup(Some(&table), id, Some([0, 2]))["named_position"],
            json!([1, 2])
        );
        assert_eq!(
            Research::lookup(Some(&table), "nonexistent", Some([0, 2]))["named_position"],
            Value::Null
        );
        for (id, t, p, status) in [
            (id, None, Some([1, 2]), "unavailable"),
            (id, Some(&table), None, "unknown"),
            (id, Some(&table), Some([0, 2]), "mismatch"),
            (id, Some(&table), Some([1, 3]), "missing"),
            ("invalid", Some(&table), Some([2, 2]), "invalid"),
        ] {
            let value = Research::lookup(t, id, p);
            assert_eq!(value["status"], status);
            assert!(value.get("state").is_none() && value.get("progress").is_none());
        }
    }
    #[test]
    fn target_and_node_changes_are_visible_even_when_both_counts_are_unchanged() {
        let mut row = sample();
        row.requirements[0].kind = "kill";
        row.requirements[0].targets = vec![35850];
        let mut newer = row.clone();
        newer.requirements[0].targets = vec![16384];
        let a = compare(&log(vec![row]), &log(vec![newer]));
        assert_eq!(
            a["changes"][0]["before"]["requirements"][0]["targets"][0],
            35850
        );
        assert_eq!(
            a["changes"][0]["after"]["requirements"][0]["targets"][0],
            16384
        );
        let mut entry = sample();
        entry.requirements[0].kind = "technology";
        entry.requirements[0].research = Some([0, 1]);
        let mut other = entry.clone();
        other.requirements[0].research = Some([0, 2]);
        assert_eq!(
            compare(&log(vec![entry]), &log(vec![other]))["changes"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }
    #[test]
    fn check_installed_files_when_requested() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let root = local_data::file_root();
        let definitions = quests::catalog(root.as_deref());
        let _fixtures = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let mut n = [0_u64; 8];
        let mut cross = [0u64; 4];
        let (mut aligned, mut shared) = (0, 0);
        for profile in &roots {
            let Ok(folders) = fs::read_dir(profile) else {
                continue;
            };
            for folder in folders.flatten() {
                let slot = folder.file_name().to_string_lossy().into_owned();
                if !crate::save_snapshots::valid_slot(&slot) {
                    continue;
                }
                for path in fs::read_dir(folder.path()).unwrap().flatten() {
                    let file = path.file_name().to_string_lossy().into_owned();
                    if !file.ends_with(".sav") || !crate::is_save_file(&file) {
                        continue;
                    }
                    let meta = path.metadata().unwrap();
                    let view = inspect(
                        &roots,
                        profile.to_str().unwrap(),
                        &slot,
                        &file,
                        meta.len(),
                        crate::file_modified_ms(&meta),
                        &definitions,
                    )
                    .unwrap();
                    assert_eq!(view["live"], false);
                    let j = &view["journal"];
                    n[0] += 1;
                    for (i, key) in ["count", "listed", "known", "technology", "conflicts"]
                        .iter()
                        .enumerate()
                    {
                        n[i + 1] += j[key].as_u64().unwrap();
                    }
                    if view["backup"]["ok"] == true {
                        n[6] += 1;
                        n[7] += view["backup"]["changes"].as_array().unwrap().len() as u64;
                    }
                    for (i, k) in ["linked", "unresolved", "kills", "tunnels"]
                        .iter()
                        .enumerate()
                    {
                        cross[i] += j["evidence"][k].as_u64().unwrap();
                    }
                    for r in j["rows"].as_array().unwrap() {
                        if r["source"] == "matched" {
                            for target in r["definition"]["targets"].as_array().unwrap() {
                                let i = target["index"].as_u64().unwrap() as usize;
                                assert_eq!(target["kind"], r["requirements"][i]["kind"]);
                                assert!(!target["items"].as_array().unwrap().is_empty());
                            }
                        } else {
                            assert!(r["definition"].is_null());
                        }
                        if r["source"] == "technology" {
                            let item = &r["research"];
                            if let Some(proof) = item.get("alignment") {
                                assert_eq!(item["status"], "mismatch");
                                assert_eq!(proof["id"], r["tech"]);
                                assert_eq!(proof["slot"], item["named_position"]);
                                assert_eq!(proof["csv"], r["requirements"][0]["research"]);
                                assert!(proof["source"]
                                    .as_str()
                                    .unwrap()
                                    .ends_with("techtree.csv"));
                                aligned += 1;
                                shared += usize::from(proof["task_count"].as_u64().unwrap() > 1);
                            }
                            if item["status"] == "matched" {
                                assert!(item["state"].is_number() && item["progress"].is_number());
                                assert_eq!(item["id"], r["tech"]);
                            } else {
                                assert!(
                                    item.get("progress").is_none() && item.get("state").is_none()
                                );
                            }
                        }
                        for c in r["requirements"].as_array().unwrap() {
                            if c["kind"] == "dig_tunnel" {
                                assert!(c["current"].is_null());
                                assert!(
                                    c["tunnel"]["unique"].as_u64().unwrap()
                                        <= c["points"].as_u64().unwrap()
                                );
                            }
                        }
                        assert_eq!(r["listed"] == true, r["position"].is_number());
                    }
                }
            }
        }
        eprintln!("journals: files={} entries={} listed={} matched={} tech={} conflicts={} backups={} differences={}",n[0],n[1],n[2],n[3],n[4],n[5],n[6],n[7]);
        eprintln!(
            "journal research: {} linked, {} unresolved, {} kill conditions, {} tunnels",
            cross[0], cross[1], cross[2], cross[3]
        );
        eprintln!("journal offset references: {aligned}, repeated names: {shared}");
        assert_eq!(cross[0] + cross[1], n[4]);
        assert!(n[0] > 0 && n[1] > 0);
    }
}
