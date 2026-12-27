//! Some journal entries point to a definition row while other entries in
//! the same journal point to a saved position. Never shift an entire journal
//! or count the same node twice as verified progress.
use super::{technology, Journal, Research};
use crate::TechNodeDef;
use serde_json::{json, Value};
use std::collections::BTreeMap;

const LIBRARY: [&str; 4] = [
    "library_craft",
    "library_healt",
    "library_mana",
    "library_skill",
];

pub(super) struct Layout {
    source: String,
    names: BTreeMap<[u32; 2], String>,
}

impl Layout {
    fn check(table: &Research, source: String, nodes: Vec<TechNodeDef>) -> Option<Self> {
        if nodes.is_empty() || nodes.len() + LIBRARY.len() != table.entries.len() {
            return None;
        }
        for (col, id) in LIBRARY.iter().enumerate() {
            if table.entries.get(&[0, col as u32])?.0 != *id {
                return None;
            }
        }
        let mut names = BTreeMap::new();
        for node in nodes {
            let row = u32::try_from(node.row).ok()?;
            let col = u32::try_from(node.column).ok()?;
            if col >= 4 || row >= 511 {
                return None;
            }
            let name = node.id.to_ascii_lowercase();
            if name.starts_with("library_")
                || table.entries.get(&[row + 1, col])?.0 != name
                || names.insert([row, col], name).is_some()
            {
                return None;
            }
        }
        Some(Self { source, names })
    }
    pub(super) fn explain(
        &self,
        table: &Research,
        journal: &Journal,
        id: &str,
        csv: [u32; 2],
    ) -> Option<Value> {
        if !self.names.get(&csv)?.eq_ignore_ascii_case(id) {
            return None;
        }
        let slot = [csv[0] + 1, csv[1]];
        let named = Research::lookup(Some(table), id, Some(slot));
        if named["status"] != "matched" {
            return None;
        }
        let task_count = journal
            .records
            .iter()
            .filter_map(technology)
            .filter(|name| name.eq_ignore_ascii_case(id))
            .count();
        if task_count == 0 {
            return None;
        }
        Some(json!({"source":self.source,"id":id,"csv":csv,"slot":slot,
            "library":LIBRARY[csv[1] as usize],"ordinary_nodes":self.names.len(),
            "task_count":task_count,"named_state":named["state"]}))
    }
}

fn unique(source: impl Iterator<Item = Layout>) -> Option<Layout> {
    let mut rows = source.take(2);
    let first = rows.next()?;
    rows.next().is_none().then_some(first)
}

pub(super) fn local(table: &Research) -> Option<Layout> {
    let root = crate::local_data::file_root()?;
    unique(
        crate::tech_tree_files_in(&root)
            .into_iter()
            .filter_map(|file| {
                let relative = file.strip_prefix(&root).ok()?.to_str()?.replace('\\', "/");
                // No embedded fallback. A second identical local tree is ambiguous.
                Layout::check(table, relative, crate::parse_tech_file(&file))
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn table() -> Research {
        let mut nodes = LIBRARY
            .iter()
            .enumerate()
            .map(|(i, id)| ([0, i as u32], id.to_string(), 1, 0.0))
            .collect::<Vec<_>>();
        nodes.extend([
            ([1, 0], "wood".into(), 2, 1.0),
            ([1, 1], "iron".into(), 0, 0.0),
            ([1, 2], "light".into(), 1, 0.3),
            ([2, 2], "power".into(), 1, 0.8),
        ]);
        Research::from_nodes(nodes).unwrap()
    }
    fn layout(t: &Research) -> Option<Layout> {
        Layout::check(
            t,
            "data/demo_techtree.csv".into(),
            crate::parse_tech_text("|wood;|iron;|light;\n;;|power;"),
        )
    }
    #[test]
    fn whole_tree_and_exact_prefix_required_even_for_an_unrelated_column() {
        let mut t = table();
        assert!(layout(&t).is_some());
        assert!(unique((0..2).filter_map(|_| layout(&t))).is_none());
        let original = t.entries[&[1, 1]].clone();
        t.entries.get_mut(&[1, 1]).unwrap().0 = "unrelated".into();
        assert!(layout(&t).is_none());
        t.entries.remove(&[1, 1]);
        t.entries.insert([2, 1], original);
        assert!(layout(&t).is_none());
        let mut reversed = table();
        reversed.entries.get_mut(&[0, 2]).unwrap().0 = "library_healt".into();
        assert!(layout(&reversed).is_none());
    }
    #[test]
    fn only_position_evidence_and_named_state_no_progress_transfer() {
        let mut t = table();
        let make = |suffix: u32, position| {
            let mut entry = super::super::tests::sample();
            entry.id = format!("power_{suffix}");
            entry.title_key = "%ExploreTechnologyTitle,#power".into();
            entry.requirements[0].kind = "technology";
            entry.requirements[0].research = Some(position);
            entry
        };
        let journal = Journal {
            records: vec![make(7, [1, 2]), make(8, [2, 2])],
            listed: 2,
        };
        let def = layout(&t).unwrap();
        let proof = def.explain(&t, &journal, "power", [1, 2]).unwrap();
        assert_eq!(proof["task_count"], 2);
        assert_eq!(proof["named_state"], 1);
        assert_eq!(proof["slot"], json!([2, 2]));
        assert_eq!(proof["library"], "library_mana");
        assert!(proof.get("progress").is_none());
        assert_eq!(
            Research::lookup(Some(&t), "power", Some([1, 2]))["status"],
            "mismatch"
        );
        assert!(def.explain(&t, &journal, "power", [2, 2]).is_none());
        assert!(def.explain(&t, &journal, "power", [0, 2]).is_none());
        assert!(def.explain(&t, &journal, "light", [0, 2]).is_none());
        t.entries.get_mut(&[2, 2]).unwrap().2 = 1.2;
        assert!(def.explain(&t, &journal, "power", [1, 2]).is_none());
    }
}
