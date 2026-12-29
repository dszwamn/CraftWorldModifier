//! Read-only topology. The game stores explicit (stage, lane) pairs, including
//! vertical arrows. Position in a flattened list is never a prerequisite.
use crate::TechNodeDef;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

type Point = (u32, u32);
#[derive(Debug, Default)]
pub(crate) struct Directions {
    pub(super) up: bool,
    pub(super) down: bool,
    pub(super) forward: bool,
}

impl Directions {
    pub(crate) fn from_cell(cell: &str) -> Self {
        let markers = cell.trim_start().split_once('|').map(|v| v.0).unwrap_or("");
        Self {
            up: markers.contains('<'),
            down: markers.contains('>'),
            forward: !markers.contains('!'),
        }
    }
}

// File rows advance to the right. Only an immediate occupied neighbor
// receives an arrow. Missing cells and "!" both end a horizontal branch.
pub(super) fn file_links(defs: &[TechNodeDef]) -> Vec<(Vec<&str>, Vec<&str>)> {
    let at: HashMap<_, _> = defs
        .iter()
        .enumerate()
        .map(|(i, n)| ((n.row, n.column), i))
        .collect();
    let mut links = vec![(Vec::new(), Vec::new()); defs.len()];
    for (i, n) in defs.iter().enumerate() {
        let flags = &n.directions;
        for (enabled, pos) in [
            (
                flags.up && n.column > 0,
                (n.row, n.column.saturating_sub(1)),
            ),
            (flags.down, (n.row, n.column + 1)),
            (flags.forward, (n.row + 1, n.column)),
        ] {
            if enabled {
                if let Some(&j) = at.get(&pos) {
                    links[i].1.push(defs[j].id.as_str());
                    links[j].0.push(n.id.as_str());
                }
            }
        }
    }
    links
}

#[derive(Default)]
pub(crate) struct Links {
    at: Point,
    parents: Vec<Point>,
    children: Vec<Point>,
    level: u32,
    library_level: Option<u32>,
}

fn u32_at(bytes: &[u8], start: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        bytes.get(start..start + 4)?.try_into().ok()?,
    ))
}

// Reciper::ExploreLineItem_v2 in the shipped symbols. Read at most the
// number of nodes on the board and reject malformed or duplicated pairs.
pub(crate) fn read<M: ctw_memory::MemorySource>(
    game: &ctw_game::Game<'_, M>,
    address: u32,
) -> Option<Links> {
    const POSITION: usize = 52;
    let buf = game
        .peek_bytes(
            address.checked_add(POSITION as u32)?,
            crate::tech_offsets::NODE_SIZE as usize - POSITION,
        )
        .filter(|b| b.len() == crate::tech_offsets::NODE_SIZE as usize - POSITION)?;
    let word = |offset: usize| u32_at(&buf, offset - POSITION);
    let pairs = |offset: usize| -> Option<Vec<Point>> {
        let (start, end, limit) = (word(offset)?, word(offset + 4)?, word(offset + 8)?);
        let span = end.checked_sub(start)?;
        if span == 0 {
            return Some(Vec::new());
        }
        if span % 8 != 0
            || span > 8 * super::live::MAX_NODES * crate::tech_offsets::GROUP_COUNT
            || end > limit
            || !ctw_game::valid_runtime_pointer(start as i32)
        {
            return None;
        }
        let bytes = game.peek_bytes(start, span as usize)?;
        if bytes.len() != span as usize {
            return None;
        }
        bytes
            .chunks_exact(8)
            .map(|b| Some((u32_at(b, 0)?, u32_at(b, 4)?)))
            .collect()
    };
    Some(Links {
        at: (word(52)?, word(56)?),
        children: pairs(72)?,
        parents: pairs(84)?,
        level: word(112)?,
        library_level: (buf[136 - POSITION] == 1).then_some(word(132)?),
    })
}

// Publish the board only after every edge agrees in both directions.
// A partial read can still supply states, never misleading arrows.
pub(crate) fn attach(rows: &mut [Value], links: Vec<Option<Links>>) -> bool {
    let Some(edges) = links.into_iter().collect::<Option<Vec<_>>>() else {
        return false;
    };
    let mut positions = HashMap::new();
    let mut ids = HashSet::new();
    if rows.is_empty() || edges.len() != rows.len() {
        return false;
    }
    for (i, (node, edge)) in rows.iter().zip(&edges).enumerate() {
        let (x, y) = edge.at;
        let Some(id) = node["id"].as_str() else {
            return false;
        };
        if x >= super::live::MAX_NODES
            || y >= crate::tech_offsets::GROUP_COUNT
            || y != node["group"]
            || id.is_empty()
            || positions.insert(edge.at, i).is_some()
            || !ids.insert(id.to_ascii_lowercase())
        {
            return false;
        }
    }
    for e in &edges {
        for (neighbors, forward) in [(&e.children, true), (&e.parents, false)] {
            let mut seen = HashSet::new();
            for pt in neighbors {
                let Some(&index) = positions.get(pt) else {
                    return false;
                };
                let back = if forward {
                    &edges[index].parents
                } else {
                    &edges[index].children
                };
                if pt == &e.at || !seen.insert(pt) || !back.contains(&e.at) {
                    return false;
                }
            }
        }
    }
    let names: Vec<_> = rows.iter().map(|n| n["id"].clone()).collect();
    let ids_for = |v: &[Point]| v.iter().map(|p| &names[positions[p]]).collect::<Vec<_>>();
    for (row, e) in rows.iter_mut().zip(edges) {
        row["x"] = json!(e.at.0);
        row["y"] = json!(e.at.1);
        row["parents"] = json!(ids_for(&e.parents));
        row["children"] = json!(ids_for(&e.children));
        row["level"] = json!((e.level > 0 && e.level < 10000).then_some(e.level));
        row["library_level"] = json!(e.library_level.filter(|v| *v <= 10000));
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_forks_stops_and_gaps_follow_the_file() {
        let defs=crate::parse_tech_text("level:2|wood;|iron;<level:3|light;|tools\n!|armor;<>|smith;;!|home\n|second;|craft;|lamp;|last");
        let links = file_links(&defs);
        assert_eq!(links[1].0, ["light"]);
        assert_eq!(links[2].1, ["iron"]);
        assert_eq!(links[5].1, ["armor", "craft"]);
        assert_eq!(links[4].0, ["wood", "smith"]);
        assert!(links[4].1.is_empty());
        assert!(links[7].0.is_empty());
        assert!(links[9].0.is_empty());
    }

    #[test]
    fn never_publish_one_sided_or_repeated_references() {
        for sources in [vec![], vec![(1, 0), (1, 0)], vec![(9, 0)], vec![(1, 0)]] {
            let mut nodes = vec![
                json!({"id":"wood","group":0}),
                json!({"id":"armor","group":0}),
            ];
            let ok = attach(
                &mut nodes,
                vec![
                    Some(Links {
                        at: (1, 0),
                        children: vec![(2, 0)],
                        ..Default::default()
                    }),
                    Some(Links {
                        at: (2, 0),
                        parents: sources.clone(),
                        ..Default::default()
                    }),
                ],
            );
            assert_eq!(ok, sources == [(1, 0)]);
            if ok {
                assert_eq!(nodes[1]["parents"], json!(["wood"]))
            } else {
                assert!(nodes[0].get("children").is_none())
            }
        }
    }

    #[test]
    #[ignore = "Reads the loaded world and installed definitions without editing either."]
    fn live_tree_links() {
        let live = crate::get_tech_tree();
        assert_eq!(live["graph_known"], true);
        let nodes = live["nodes"].as_array().unwrap();
        let catalog = crate::get_tech_definitions();
        let mut count = 0;
        let mut compared = 0;
        let mut sources = HashSet::new();
        for row in nodes {
            let detail =
                super::super::detail::inspect(&live, &catalog, row["id"].as_str().unwrap());
            assert_eq!(detail["ok"], true);
            for (side, key) in [("parents", "prerequisites"), ("children", "next_nodes")] {
                let ids: Vec<_> = detail[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|n| &n["id"])
                    .collect();
                assert_eq!(json!(ids), row[side]);
            }
            count += row["children"].as_array().unwrap().len();
            if let Some(file) = detail["node"]["definition_file"].as_str() {
                sources.insert(file.to_owned());
                let tree = catalog["trees"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|t| t["file"] == file)
                    .unwrap();
                let declared = tree["nodes"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|n| n["id"] == row["id"])
                    .unwrap();
                for key in ["parents", "children"] {
                    let set = |r: &Value| {
                        r[key]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|id| id.as_str().unwrap().to_lowercase())
                            .collect::<HashSet<_>>()
                    };
                    assert_eq!(set(row), set(declared), "{} {key}", row["id"]);
                }
                compared += 1;
            }
        }
        eprintln!(
            "TECH {} nodes, {count} verified arrows, {compared} matched definitions, {sources:?}",
            nodes.len()
        );
        if let Some(path) = std::env::var_os("CTW_TECH_UI_FIXTURE") {
            let mut sample = live.clone();
            for row in sample["nodes"].as_array_mut().unwrap() {
                row.as_object_mut().unwrap().remove("address");
            }
            for k in ["pid", "world_session", "tree_key"] {
                sample.as_object_mut().unwrap().remove(k);
            }
            let fixture = json!({"live":sample,"files":catalog});
            std::fs::write(path, serde_json::to_vec(&fixture).unwrap()).unwrap();
        }
    }
}
