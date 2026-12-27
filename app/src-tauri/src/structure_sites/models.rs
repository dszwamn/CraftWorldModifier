//! A registration gives us an origin and extent, never the list of tiles to remove.
//! A template supplies individual named layers and exact, relative fixture anchors.
use super::*;
use ctw_structure::{
    portal_room::{resource_ids, PortalRoom},
    template::Template,
    template_objects::Marker,
};
use std::path::Path;

#[derive(Clone, Debug)]
pub(super) struct Pattern {
    pub file: String,
    pub name: String,
    pub variant: Option<usize>,
    pub digest: String,
    // Sparse template offsets, always relative to the actual placed footprint.
    pub cells: Vec<(usize, usize, Tile)>,
    pub markers: Vec<Marker>,
}
type Shape = (usize, usize);

#[derive(Default)]
pub(super) struct Library {
    pub patterns: BTreeMap<Shape, Vec<Pattern>>,
    pub incomplete: BTreeSet<Shape>,
}

fn family(file: &str, kind: u32) -> bool {
    let cave = file.starts_with("stone_eater_room_")
        || file
            .strip_prefix("grotto")
            .and_then(|s| s.strip_suffix(".map"))
            .is_some_and(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_digit()));
    matches!((kind, cave), (0, false) | (1, true))
}

fn bounds(item: &Value) -> Option<Shape> {
    let [x, y, r, b] = serde_json::from_value::<[usize; 4]>(item["bounds"].clone()).ok()?;
    Some((
        r.checked_sub(x)?.checked_add(1)?,
        b.checked_sub(y)?.checked_add(1)?,
    ))
}

fn translated(
    tiles: impl Iterator<Item = (usize, usize, Tile)>,
    ids: &BTreeMap<u16, u16>,
    shape: Shape,
) -> Option<Vec<(usize, usize, Tile)>> {
    let mut filled = BTreeSet::new();
    let target = |id| {
        if id == EMPTY {
            Some(EMPTY)
        } else {
            ids.get(&id).copied()
        }
    };
    let mut result = vec![];
    for (x, y, (front, inner)) in tiles {
        if x >= shape.0
            || y >= shape.1
            || (front, inner) == (EMPTY, EMPTY)
            || !filled.insert((x, y))
        {
            return None;
        }
        result.push((x, y, (target(front)?, target(inner)?)));
    }
    result.sort_by_key(|(x, y, _)| (*y, *x));
    (!result.is_empty()).then_some(result)
}

fn title(item: &Value) -> String {
    let file = item["file"].as_str().unwrap_or_default();
    for (prefix, kind) in [
        ("grotto", "天然洞穴"),
        ("stone_eater_room_", "食石兽房间"),
        ("room_mine_", "矿井房间"),
    ] {
        if let Some(id) = file
            .strip_prefix(prefix)
            .and_then(|s| s.strip_suffix(".map"))
            .filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        {
            return format!("{kind} {id}");
        }
    }
    item["name"].as_str().unwrap_or(file).to_owned()
}

impl Library {
    pub fn load(
        root: &Path,
        entries: &[Value],
        regs: &[Registration],
        names: &BTreeMap<u16, String>,
    ) -> Self {
        let mut library = Self::default();
        let needed: BTreeSet<_> = regs.iter().map(|r| r.bounds.shape()).collect();
        let resources: Vec<_> = names.iter().map(|(&i, s)| (i, s.as_str())).collect();
        for item in entries {
            let Some(file) = item["file"].as_str() else {
                continue;
            };
            let segmented = matches!(file, "portal.map" | "primal_portal.map");
            let Some(shape) = bounds(item) else { continue };
            if !segmented && !needed.contains(&shape) {
                continue;
            }
            let Some((t, bytes)) = crate::room_templates::checked_file(root, item) else {
                if !segmented {
                    library.incomplete.insert(shape);
                }
                continue;
            };
            let hash = crate::save_snapshots::digest(&bytes);
            let ids = resource_ids(&t, resources.iter().copied());
            if segmented {
                library.add_combinations(item, &t, &bytes, &ids, &needed, hash);
                continue;
            }
            let Ok(table) = t.objects(&bytes) else {
                library.incomplete.insert(shape);
                continue;
            };
            if table.segment_count != 0 {
                continue;
            }
            let markers = if table.skipped == 0 && table.markers.is_empty() {
                vec![]
            } else if let Some(m) = table.fixed_markers(&t) {
                m
            } else {
                continue;
            };
            let [left, top, _, _] = t.grid.bounds;
            let mapped = t.cells.iter().map(|&(idx, a, b)| {
                (
                    (idx % t.grid.width).saturating_sub(left) as usize,
                    (idx / t.grid.width).saturating_sub(top) as usize,
                    (a.unwrap_or(EMPTY), b.unwrap_or(EMPTY)),
                )
            });
            let Some(cells) = translated(mapped, &ids, shape) else {
                continue;
            };
            library.patterns.entry(shape).or_default().push(Pattern {
                file: file.into(),
                name: title(item),
                variant: None,
                digest: hash,
                cells,
                markers,
            });
        }
        library
    }
    fn add_combinations(
        &mut self,
        item: &Value,
        t: &Template,
        bytes: &[u8],
        ids: &BTreeMap<u16, u16>,
        needed: &BTreeSet<Shape>,
        hash: String,
    ) {
        let Some(room) = PortalRoom::from_template(t, bytes) else {
            return;
        };
        let file = item["file"].as_str().unwrap_or_default();
        let (key, name) = if file == "portal.map" {
            ("portal", "主传送门房间")
        } else {
            ("primal_portal", "原始传送门房间")
        };
        for v in 1..=room.variant_count() {
            let Some((w, h, source)) = room.material_variant(v) else {
                continue;
            };
            if !needed.contains(&(w, h)) {
                continue;
            }
            let Some(markers) = room.variant_markers(v, w, h) else {
                continue;
            };
            if !markers.iter().any(|m| m.id == key) {
                continue;
            }
            let Some(cells) = translated(source.iter().copied(), ids, (w, h)) else {
                continue;
            };
            self.patterns.entry((w, h)).or_default().push(Pattern {
                file: file.into(),
                name: name.into(),
                variant: Some(v),
                digest: hash.clone(),
                cells,
                markers,
            });
        }
    }

    // Distinct IDs are resolved by name in this particular world's block table.
    // A player block in a template hole or on the opposite layer is irrelevant.
    pub fn identify<'a>(&'a self, frame: &Frame, r: &Registration) -> Result<&'a Pattern> {
        let b = r.bounds;
        if self.incomplete.contains(&b.shape()) {
            return Err("同尺寸模板缺失或无法核对，已保留".into());
        }
        let mut hit = None;
        for pattern in self.patterns.get(&b.shape()).into_iter().flatten() {
            if !family(&pattern.file, r.kind) || pattern.cells.is_empty() {
                continue;
            }
            if !pattern.cells.iter().all(|&(dx, dy, (f, i))| {
                let Some((front, inner)) = frame.at(b.col + dx, b.row + dy) else {
                    return false;
                };
                (f == EMPTY || f == front) && (i == EMPTY || i == inner)
            }) {
                continue;
            }
            // Require the actual portal and the correct door configuration in
            // addition to all layers for the assembled one- and two-door rooms.
            if pattern.variant.is_some()
                && !pattern
                    .markers
                    .iter()
                    .all(|m| frame.objects.iter().any(|o| o.at(b, m)))
            {
                continue;
            }
            if hit.replace(pattern).is_some() {
                return Err("有多个吻合模板，无法唯一判定归属".into());
            }
        }
        hit.ok_or_else(|| "未找到逐层吻合的唯一模板，已保留原有地形与对象".to_owned())
    }
}
