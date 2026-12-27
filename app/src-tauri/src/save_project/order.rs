//! Explicit bulk staging by recorded column and node ordinal. The disk
//! positions do not prove prerequisite rules, level gates or rewards.
use super::{coherent, indexed, save_table, technology, Change, Result, Source};
use crate::save_tech_payload;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, Clone)]
struct Node {
    id: String,
    group: u32,
    position: u32,
    state: i64,
    selected: bool,
    library: bool,
    gap: bool,
    column: bool,
    overridden: bool,
}

#[derive(Debug, Serialize)]
struct Order {
    rows: Vec<Node>,
    columns: Vec<Change>,
    whole: Vec<Change>,
}

/// Only a directly selected library entry joins a column plan. A whole
/// tree plan explicitly includes all rows, including these four entries.
fn order(raw: &[u8], changes: &[Change], selected: &[String]) -> Result<Order> {
    let disk = save_table(raw, true)?;
    let index = indexed(&disk)?;
    if changes.len() > disk.len() || selected.len() > disk.len() {
        return Err("节点数量超过存档记录".into());
    }
    let mut wanted = BTreeSet::new();
    for id in selected {
        if !index
            .get(&id.to_ascii_lowercase())
            .is_some_and(|row| row.id == *id)
            || !wanted.insert(id.as_str())
        {
            return Err("已选节点有重复或不存在，请重新选择".into());
        }
    }
    let preview = technology(raw, &disk, changes)?;
    let mut rows = BTreeMap::new();
    let mut max = BTreeMap::<u32, u32>::new();
    for row in &disk {
        if !coherent(row.value, row.progress) {
            return Err(format!("{} 的进度与状态不一致，未创建批量方案", row.id));
        }
        let (_, state, _, position, group, _) =
            save_tech_payload(&preview, row.payload).ok_or("存档科技序号不完整")?;
        let library = row.id.to_ascii_lowercase().starts_with("library_");
        let selected = wanted.contains(row.id.as_str());
        if selected && !library {
            let end = max.entry(group).or_default();
            *end = (*end).max(position);
        }
        let node = Node {
            id: row.id.clone(),
            group,
            position,
            state: i64::from(state),
            selected,
            library,
            gap: false,
            column: false,
            overridden: i64::from(state) != row.value && state != 2,
        };
        if rows.insert((group, position), node).is_some() {
            return Err("同一列存在重复序号，无法列出准确范围".into());
        }
    }
    let mut previous = None;
    let mut columns = BTreeSet::new();
    for node in rows.values_mut() {
        node.gap = if let Some((group, position)) = previous {
            if node.group == group {
                node.position != position + 1
            } else {
                node.position > 0
            }
        } else {
            node.position > 0
        };
        previous = Some((node.group, node.position));
        node.column = node.selected
            || (!node.library
                && max
                    .get(&node.group)
                    .is_some_and(|&end| node.position <= end));
        if node.column {
            columns.insert(node.id.clone());
        }
    }
    let edited: BTreeMap<_, _> = changes.iter().map(|c| (c.id.as_str(), c)).collect();
    let proposed = |all: bool| {
        disk.iter()
            .filter_map(|r| {
                if all || columns.contains(&r.id) {
                    (r.value != 2).then(|| Change {
                        id: r.id.clone(),
                        progress: r.progress,
                        before: r.value,
                        after: 2,
                    })
                } else {
                    edited.get(r.id.as_str()).copied().cloned()
                }
            })
            .collect::<Vec<_>>()
    };
    let result = Order {
        rows: rows.into_values().collect(),
        columns: proposed(false),
        whole: proposed(true),
    };
    for changes in [&result.columns, &result.whole] {
        let _ = technology(raw, &disk, changes)?;
    }
    Ok(result)
}

/// Fresh read on every opening. The draft is still reviewed and compared
/// against the same source through the ordinary project export command.
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn review_technology_order(source: Source, plan: Input) -> Value {
    let run = || -> Result<Value> {
        let raw = source.read(&crate::save_roots())?;
        let report = order(&raw, &plan.technology, &plan.selected)?;
        let rows = report
            .rows
            .iter()
            .map(|r| json!({"id":r.id,"group":r.group,"position":r.position}))
            .collect::<Vec<_>>();
        let definitions =
            crate::tech_catalog::detail::saved_links(&rows, &crate::get_tech_definitions());
        Ok(
            json!({"ok":true,"read_only":true,"source_sha256":source.sha256(),"file":source.file(),
            "report":report,"definitions":definitions}),
        )
    };
    run().unwrap_or_else(super::failure)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Input {
    technology: Vec<Change>,
    selected: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(duplicate: bool) -> Vec<u8> {
        let mut b = vec![0u8; 32];
        b.extend(6u32.to_le_bytes());
        for (name, group, n, state, progress) in [
            ("library_craft", 0u32, 0u32, 1u32, 0.375f32),
            ("later", 0, 3, 0, 0.0),
            ("first", 0, 1, 1, 0.25),
            ("middle", 0, if duplicate { 3 } else { 2 }, 2, 1.0),
            ("hole", 1, 2, 0, 0.0),
            ("library_skill", 1, 0, 1, 0.0),
        ] {
            b.extend((name.len() as u32 + 1).to_le_bytes());
            b.extend(name.as_bytes());
            b.push(0);
            b.extend(progress.to_le_bytes());
            b.extend(state.to_le_bytes());
            b.extend(0u32.to_le_bytes());
            b.extend(n.to_le_bytes());
            b.extend(group.to_le_bytes());
            b.extend(1u16.to_le_bytes());
        }
        b.extend([55u8; 31]);
        b
    }
    #[test]
    fn draft_conflicts_partial_research_and_gaps_are_explicit() {
        let b = fixture(false);
        let changes = [
            Change {
                id: "middle".into(),
                before: 2,
                after: 0,
                progress: 1.0,
            },
            Change {
                id: "hole".into(),
                before: 0,
                after: 1,
                progress: 0.0,
            },
        ];
        let report = order(&b, &changes, &["later".into()]).unwrap();
        let names = |a: &[Change]| a.iter().map(|c| c.id.clone()).collect::<Vec<_>>();
        assert_eq!(names(&report.columns), ["later", "first", "hole"]);
        assert_eq!(report.columns[2], changes[1]);
        assert_eq!(report.columns[1].progress, 0.25);
        assert_eq!(report.rows.iter().filter(|r| r.gap).count(), 1);
        assert!(report.rows.last().unwrap().gap);
        assert_eq!(report.rows.iter().filter(|r| r.overridden).count(), 2);
        assert!(!report.rows[0].column);
        assert_eq!(report.rows.iter().filter(|r| r.column).count(), 3);
        assert_eq!(report.whole.len(), 5);
        let lib = order(&b, &[], &["library_craft".into()]).unwrap();
        assert_eq!(names(&lib.columns), ["library_craft"]);
        assert!(order(&b, &[], &[]).unwrap().columns.is_empty());
    }
    #[test]
    fn unknown_ambiguous_or_stale_inputs_never_produce_a_partial_tree() {
        let b = fixture(false);
        assert!(order(&fixture(true), &[], &[])
            .unwrap_err()
            .contains("重复序号"));
        for ids in [
            vec!["other".into()],
            vec!["FIRST".into()],
            vec!["first".into(), "first".into()],
        ] {
            assert!(order(&b, &[], &ids).is_err());
        }
        let stale = Change {
            id: "first".into(),
            before: 1,
            after: 2,
            progress: 0.4,
        };
        assert!(order(&b, &[stale], &[]).is_err());
        let mut invalid = b;
        let at = save_table(&invalid, true).unwrap()[1].payload;
        invalid[at..at + 4].copy_from_slice(&0.5f32.to_le_bytes());
        assert!(order(&invalid, &[], &[]).unwrap_err().contains("不一致"));
    }
    #[test]
    fn configured_world_technology_links() {
        let Ok(files) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let Some(root) = std::env::var_os("CTW_EQUIPMENT_ROOT") else {
            return;
        };
        let catalog =
            crate::tech_catalog::read(Some(std::path::Path::new(&root)), &Default::default());
        let mut counts = [0usize; 4];
        let mut linked = 0;
        for path in files.split('|').filter(|p| p.ends_with(".sav")) {
            let raw = std::fs::read(path).unwrap();
            let report = order(&raw, &[], &[]).unwrap();
            let rows = report
                .rows
                .iter()
                .map(|r| json!({"id":r.id,"group":r.group,"position":r.position}))
                .collect::<Vec<_>>();
            let links = crate::tech_catalog::detail::saved_links(&rows, &catalog);
            let hits = links["matches"].as_u64().unwrap() as usize;
            counts[hits.min(3)] += 1;
            let nodes = links["nodes"].as_array().unwrap();
            if hits == 1 {
                assert_eq!(
                    nodes.len(),
                    report.rows.iter().filter(|r| !r.library).count()
                );
                linked += nodes
                    .iter()
                    .map(|n| n["recipes"].as_array().unwrap().len())
                    .sum::<usize>();
            } else {
                assert!(nodes.is_empty());
            }
        }
        eprintln!("Saved definitions: 0/1/2/3+ matches {counts:?}, {linked} verified recipe links");
        assert!(counts.iter().sum::<usize>() > 0);
    }

    #[test]
    fn installed_whole_and_column_drafts_round_trip_when_requested() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let (mut worlds, mut nodes, mut gaps, mut changed, mut partial, mut narrow, mut unchanged) =
            (0, 0, 0, 0, 0, 0, 0);
        let _fixtures = crate::test_saves::isolated();
        for path in crate::save_map::paths(&crate::save_roots()) {
            let bytes = crate::save_map::stable_file(&path).unwrap();
            if crate::read_u32_at(&bytes, 4) != Some(crate::SAVE_VERSION) {
                continue;
            }
            let disk = save_table(&bytes, true).unwrap();
            let selected = disk
                .iter()
                .filter(|r| !r.id.starts_with("library_"))
                .max_by_key(|r| crate::save_tech_payload(&bytes, r.payload).unwrap().3)
                .unwrap();
            let report = order(&bytes, &[], std::slice::from_ref(&selected.id)).unwrap();
            let first = technology(&bytes, &disk, &report.columns).unwrap();
            let all = technology(&bytes, &disk, &report.whole).unwrap();
            let target = save_table(&all, true).unwrap();
            assert_eq!(target.len(), disk.len());
            let mut reverse = all.clone();
            let mut one = first.clone();
            for (before, after) in disk.iter().zip(&target) {
                assert_eq!((&before.id, before.payload), (&after.id, after.payload));
                assert_eq!((after.value, after.progress), (2, 1.0));
                let node = report.rows.iter().find(|r| r.id == before.id).unwrap();
                let at = before.payload;
                let (value, state, ..) = save_tech_payload(&first, at).unwrap();
                if node.column {
                    assert_eq!((state, value), (2, 1.0));
                    assert!(!node.library);
                    one[at..at + 8].copy_from_slice(&bytes[at..at + 8]);
                } else {
                    assert_eq!((i64::from(state), value), (before.value, before.progress));
                    unchanged += 1;
                }
                if before.value != 2 {
                    reverse[at..at + 8].copy_from_slice(&bytes[at..at + 8]);
                }
            }
            assert_eq!(one, bytes);
            assert_eq!(reverse, bytes);
            assert_eq!(
                ctw_structure::quest_log::parse(&all).unwrap(),
                ctw_structure::quest_log::parse(&bytes).unwrap()
            );
            worlds += 1;
            nodes += disk.len();
            changed += report.whole.len();
            narrow += report.columns.len();
            partial += disk
                .iter()
                .filter(|r| r.value == 1 && r.progress > 0.0)
                .count();
            gaps += report.rows.iter().filter(|r| r.gap).count();
        }
        eprintln!("technology order: {worlds} worlds, {nodes} nodes, {gaps} gaps, {changed} completed, {partial} partial, {narrow} column changes, {unchanged} outside column");
        assert!(worlds > 0 && nodes >= worlds);
    }
}
