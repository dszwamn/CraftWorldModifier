//! Read-only segment reconstruction. Only portal.map was observed in live captures.
//! A matching template does not establish ownership, even when all layers match.
use crate::{encode_mask, template::Template, template_objects::Marker, Cells};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

type Tile = (u16, u16);
const EMPTY: u16 = u16::MAX;
const CORE: (usize, usize) = (9, 7);
const OBJECT_ROW: usize = 12;

#[derive(Debug)]
pub struct PortalRoom {
    top: usize,
    height: usize,
    markers: [(&'static str, usize); 2],
    variants: Vec<Variant>,
}
#[derive(Debug)]
struct Variant {
    columns: Vec<usize>,
    anchors: [Option<usize>; 2],
    cells: Vec<(usize, usize, Tile)>,
}

fn word(b: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

impl PortalRoom {
    pub fn from_template(template: &Template, bytes: &[u8]) -> Option<Self> {
        let g = &template.grid;
        let (top, portal) = match g.version {
            616 | 623 => (4, "portal"),
            629 => (5, "primal_portal"),
            _ => return None,
        };
        if (g.width, g.height, g.bounds) != (56, 21, [3, top as u32, 52, 17]) {
            return None;
        }
        let full_height = 18 - top;
        let markers = [(portal, 13), ("prison_door", 51)];
        let objects = template.objects(bytes).ok()?;
        if objects.skipped != 0
            || objects.segment_count != 9
            || objects.markers.len() != 2
            || !markers.iter().all(|&(id, x)| {
                objects
                    .markers
                    .iter()
                    .any(|m| m.id == id && m.col == x && m.row == OBJECT_ROW)
            })
        {
            return None;
        }
        let tail = bytes;
        let start = objects.segment_start;
        let mut sets: [Vec<(usize, usize)>; 3] = Default::default();
        let mut covered = BTreeSet::new();
        for i in 0..9 {
            let o = start + 4 + i * 32;
            let x = word(tail, o)? as usize;
            let y = word(tail, o + 4)? as usize;
            let width = word(tail, o + 8)? as usize;
            let height = word(tail, o + 12)? as usize;
            let group = word(tail, o + 16)? as usize;
            if word(tail, o + 20) != Some(1)
                || word(tail, o + 24) != Some(1)
                || width == 0
                || x < 3
                || x.checked_add(width)? > 53
                || y < top
                || height == 0
                || y.checked_add(height)? > top + full_height
            {
                return None;
            }
            for c in x..x + width {
                if (CORE.0..CORE.0 + CORE.1).contains(&c) || !covered.insert(c) {
                    return None;
                }
                if template.cells.iter().any(|(idx, _, _)| {
                    let idx = *idx as usize;
                    idx % 56 == c && !(y..y + height).contains(&(idx / 56))
                }) {
                    return None;
                }
            }
            sets.get_mut(group)?.push((x, width));
        }
        if sets.each_ref().map(Vec::len) != [3, 4, 2] {
            return None;
        }
        let mut tiles = vec![(EMPTY, EMPTY); 56 * full_height];
        for &(index, front, inner) in &template.cells {
            let pos = (index as usize).checked_sub(top * 56)?;
            let col = pos % 56;
            if !covered.contains(&col) && !(CORE.0..CORE.0 + CORE.1).contains(&col) {
                return None;
            }
            *tiles.get_mut(pos)? = (front.unwrap_or(EMPTY), inner.unwrap_or(EMPTY));
        }
        let mut variants = Vec::new();
        for &left in &sets[0] {
            for &middle in &sets[1] {
                for &right in &sets[2] {
                    let columns: Vec<_> = [left, middle, CORE, right]
                        .into_iter()
                        .flat_map(|(x, w)| x..x + w)
                        .collect();
                    let anchors = markers.map(|(_, x)| columns.iter().position(|&c| c == x));
                    let mut cells = Vec::new();
                    for (dx, x) in columns.iter().enumerate() {
                        for dy in 0..full_height {
                            let pair = tiles[dy * 56 + x];
                            if pair != (EMPTY, EMPTY) {
                                cells.push((dx, dy, pair));
                            }
                        }
                    }
                    variants.push(Variant {
                        columns,
                        anchors,
                        cells,
                    });
                }
            }
        }
        Some(Self {
            variants,
            top,
            height: full_height,
            markers,
        })
    }

    fn markers_for(&self, variant: &Variant) -> Vec<Marker> {
        variant
            .anchors
            .iter()
            .enumerate()
            .filter_map(|(i, anchor)| {
                anchor.map(|col| Marker {
                    id: self.markers[i].0.to_owned(),
                    col,
                    row: OBJECT_ROW - self.top,
                })
            })
            .collect()
    }

    /// Count of validated segment combinations, including one-door variants.
    pub fn variant_count(&self) -> usize {
        self.variants.len()
    }

    /// A one-based combination uses the same origin as its layer comparison.
    /// Only empty bottom rows may be omitted by a shorter registration.
    pub fn variant_markers(
        &self,
        number: usize,
        width: usize,
        height: usize,
    ) -> Option<Vec<Marker>> {
        let v = self.variants.get(number.checked_sub(1)?)?;
        if width != v.columns.len()
            || height > self.height
            || v.cells.iter().map(|c| c.1).max()?.checked_add(1)? != height
        {
            return None;
        }
        let anchors = self.markers_for(v);
        anchors
            .iter()
            .all(|m| m.col < width && m.row < height)
            .then_some(anchors)
    }

    /// Keep the same top-left as the numbered preview. Exclude empty bottom rows.
    pub fn material_variant(
        &self,
        number: usize,
    ) -> Option<(usize, usize, &[(usize, usize, Tile)])> {
        let v = self.variants.get(number.checked_sub(1)?)?;
        Some((
            v.columns.len(),
            v.cells.iter().map(|c| c.1).max()? + 1,
            &v.cells,
        ))
    }

    // Use the same template resource dictionary as the ordinary grid preview.
    pub fn previews(&self) -> Vec<Value> {
        let layer = |id| (id != EMPTY).then_some(id);
        self.variants.iter().map(|v|json!({
            "width":v.columns.len(),"height":self.height,"columns":v.columns,
            "cells":v.cells.iter().map(|&(x,y,(a,b))|json!([y*v.columns.len()+x,layer(a),layer(b)])).collect::<Vec<_>>(),
            "markers":self.markers_for(v)
        })).collect()
    }

    /// Compare a segment combination by its occupied bounds. For example,
    /// a shorter variant may leave two wholly empty rows at its bottom.
    /// Never pass these candidates to locate or to the ownership logic.
    pub fn compare_variants(
        &self,
        map: &[Tile],
        width: usize,
        bounds: [usize; 4],
        ids: &BTreeMap<u16, u16>,
    ) -> Vec<(usize, crate::layer_review::Comparison)> {
        self.variants
            .iter()
            .enumerate()
            .filter_map(|(i, variant)| {
                if bounds[2] != variant.columns.len() || bounds[3] > self.height {
                    return None;
                }
                let result = crate::layer_review::compare(
                    map,
                    width,
                    bounds,
                    variant.cells.iter().copied(),
                    ids,
                )?;
                Some((i + 1, result))
            })
            .collect()
    }

    // Only the paired-door variants have independent registration evidence.
    pub fn locate(
        &self,
        map: &[Tile],
        width: usize,
        bounds: [usize; 4],
        objects: &[Value],
        ids: &BTreeMap<u16, u16>,
    ) -> Option<Value> {
        let [left, top, w, h] = bounds;
        if width == 0
            || map.len() % width != 0
            || h != self.height
            || left.checked_add(w)? > width
            || top.checked_add(h)? > map.len() / width
        {
            return None;
        }
        let mut hit = None;
        for (variant_index, variant) in self.variants.iter().enumerate() {
            if variant.columns.len() != w {
                continue;
            }
            let [Some(portal), Some(door)] = variant.anchors else {
                continue;
            };
            let mut paired = Vec::new();
            for (n, dx) in [portal, door].iter().enumerate() {
                let id = self.markers[n].0;
                let mut same = objects.iter().filter(|o| {
                    o["id"] == id
                        && o["col"] == left + dx
                        && o["row"] == top + (OBJECT_ROW - self.top)
                });
                if let Some(obj) = same.next() {
                    if same.next().is_none() {
                        paired.push(json!({"id":id,"col":obj["col"],"row":obj["row"]}));
                    }
                }
            }
            if paired.len() != 2 {
                continue;
            }
            let Some(mut result) = check_layers(map, width, bounds, &variant.cells, ids) else {
                continue;
            };
            if hit.is_some() {
                return None;
            }
            result["mask_source"] = json!("portal-segments");
            result["name"] = json!(if self.markers[0].0 == "portal" {
                "主传送门房间"
            } else {
                "原始传送门房间"
            });
            result["focus_col"] = json!(left + portal);
            result["focus_row"] = json!(top + (OBJECT_ROW - self.top));
            let matched = &mut result["template_match"];
            matched["file"] = json!(format!("{}.map", self.markers[0].0));
            matched["kind"] = json!("segments");
            matched["variant"] = json!(variant_index + 1);
            matched["columns"] = json!(variant.columns);
            matched["objects"] = json!(paired);
            hit = Some(result);
        }
        hit
    }
}

/// Compare only the contributed layers. Unrelated material in holes and on
/// unused layers is counted separately and never included in the mask.
pub(crate) fn check_layers(
    map: &[Tile],
    width: usize,
    bounds: [usize; 4],
    cells: &[(usize, usize, Tile)],
    ids: &BTreeMap<u16, u16>,
) -> Option<Value> {
    let [left, top, w, h] = bounds;
    if width == 0
        || map.len() % width != 0
        || cells.is_empty()
        || w > 400
        || h > 400
        || left.checked_add(w)? > width
        || top.checked_add(h)? > map.len() / width
    {
        return None;
    }
    let mut occupied = Cells::new();
    let mut lines = vec![vec![b'0'; w]; h];
    let mut expected = Vec::with_capacity(cells.len());
    let mut extra = 0;
    let mut counts = [0; 4];
    for &(x, y, (a, b)) in cells {
        if x >= w || y >= h || (a, b) == (EMPTY, EMPTY) {
            return None;
        }
        let (front, inner) = map[(top + y) * width + left + x];
        if (a != EMPTY && (front == EMPTY || ids.get(&a) != Some(&front)))
            || (b != EMPTY && (inner == EMPTY || ids.get(&b) != Some(&inner)))
        {
            return None;
        }
        let bits = usize::from(a != EMPTY) + 2 * usize::from(b != EMPTY);
        lines[y][x] = b'0' + bits as u8;
        counts[bits] += 1;
        // Only compare layers contributed by the room on a later map refresh.
        expected.push(json!([
            y * w + x,
            (a != EMPTY).then_some(front),
            (b != EMPTY).then_some(inner)
        ]));
        occupied.insert(((left + x) as i64, (top + y) as i64));
    }
    if occupied.len() != cells.len() {
        return None;
    }

    for (y, line) in lines.iter().enumerate() {
        for (x, &bits) in line.iter().enumerate() {
            let (a, b) = map[(top + y) * width + left + x];
            extra += usize::from(a != EMPTY && (bits - b'0') & 1 == 0);
            extra += usize::from(b != EMPTY && (bits - b'0') & 2 == 0);
        }
    }
    let mut result = encode_mask(&occupied);
    result["mask_confidence"] = json!("template");
    result["occupancy_state"] = json!("template");
    result["can_delete"] = json!(false);
    result["focus_bounds"] = result["occupied_bounds"].clone();
    result["template_match"] = json!({
        "expected":expected,
        "bounds":{"col":left,"row":top,"width":w,"height":h},
        "other_layers":extra,
        "front_only":counts[1],"inner_only":counts[2],"both":counts[3],
        "layers":lines.into_iter().map(|line|String::from_utf8(line).unwrap()).collect::<Vec<_>>()
    });

    Some(result)
}

/// Resolve resource names once. Identifiers in a .map file can change between builds.
pub fn resource_ids<'a>(
    template: &Template,
    rows: impl IntoIterator<Item = (u16, &'a str)>,
) -> BTreeMap<u16, u16> {
    let mut lookup = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut ambiguous = BTreeSet::new();
    for (id, name) in rows {
        if id == EMPTY {
            continue;
        }
        if !seen.insert(id) {
            ambiguous.insert(id);
        }
        lookup
            .entry(name.to_ascii_lowercase())
            .and_modify(|v| *v = None)
            .or_insert(Some(id));
    }
    let mut unique = BTreeSet::new();
    for name in template.names.values() {
        let key = name.to_ascii_lowercase();
        if !unique.insert(key.clone()) {
            lookup.remove(&key);
        }
    }
    template
        .names
        .iter()
        .filter_map(|(&id, name)| {
            let target = (*lookup.get(&name.to_ascii_lowercase())?)?;
            (!ambiguous.contains(&target)).then_some((id, target))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::decode;
    use std::{fs, path::PathBuf};

    fn root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/research/portal-clean-room-20261026")
    }
    fn tiles(file: &str) -> Vec<Tile> {
        let bytes = fs::read(root().join(file)).unwrap();
        assert_eq!(bytes.len(), 230 * 100 * 32);
        bytes
            .chunks_exact(32)
            .map(|b| {
                (
                    u16::from_le_bytes([b[0], b[1]]),
                    u16::from_le_bytes([b[2], b[3]]),
                )
            })
            .collect()
    }
    fn original() -> Vec<u8> {
        fs::read(root().join("reentry-20261026/portal.map.source.bin")).unwrap()
    }
    fn objects() -> Vec<Value> {
        let sample: Value = serde_json::from_slice(
            &fs::read(root().join("reentry-20261026/reentry_spawn_mask.json")).unwrap(),
        )
        .unwrap();
        sample["associated_objects"].as_array().unwrap().iter().map(|o|json!({
            "id":o["name"],"col":o["col"].as_f64().unwrap().floor() as u32,"row":o["row"].as_f64().unwrap().floor() as u32
        })).collect()
    }

    fn check_captures(bytes: &[u8]) {
        let tpl = decode(bytes).unwrap();
        let room = PortalRoom::from_template(&tpl, bytes).unwrap();
        let old = decode(&original()).unwrap();
        let ids = resource_ids(
            &tpl,
            old.names.iter().map(|(&id, name)| (id, name.as_str())),
        );
        assert_eq!(ids.len(), old.names.len());
        let cleared = tiles("deletion-20261026/post_delete_recheck_map_tiles.bin");
        let mut old_objects = Vec::new();
        let tsv =
            fs::read_to_string(root().join("deletion-20261026/pre_delete_objects.tsv")).unwrap();
        let remaining =
            fs::read_to_string(root().join("deletion-20261026/post_delete_recheck_objects.tsv"))
                .unwrap();
        let removed: Vec<_> = tsv
            .lines()
            .skip(1)
            .filter(|line| !remaining.lines().any(|after| &after == line))
            .collect();
        assert_eq!(removed.len(), 2);
        assert!(remaining
            .lines()
            .all(|line| tsv.lines().any(|before| before == line)));
        for line in tsv.lines().skip(1) {
            let fields: Vec<_> = line.split_whitespace().collect();
            let id = match fields[1] {
                "01148504" => "portal",
                "01157290" => "prison_door",
                _ => continue,
            };
            old_objects.push(json!({"id":id,"col":fields[3].parse::<f64>().unwrap() as u32,"row":fields[4].parse::<f64>().unwrap() as u32}));
        }
        for (file, bounds, objs, count, front, inner, both) in [
            (
                "deletion-20261026/pre_delete_map_tiles.bin",
                [104, 66, 23, 14],
                old_objects,
                216,
                2,
                97,
                117,
            ),
            (
                "reentry-20261026/map_tiles.bin",
                [107, 66, 18, 14],
                objects(),
                172,
                0,
                77,
                95,
            ),
        ] {
            let live = tiles(file);
            let hit = room
                .locate(&live, 230, bounds, &objs, &ids)
                .expect("unique template");
            assert_eq!(hit["occupied_cells"], count);
            assert!(!crate::exact_mask(&hit));
            assert_eq!(hit["can_delete"], false);
            let detail = &hit["template_match"];
            assert_eq!(detail["objects"].as_array().unwrap().len(), 2);
            if file.contains("pre_delete") {
                for line in &removed {
                    let fields: Vec<_> = line.split_whitespace().collect();
                    let key = match fields[1] {
                        "01148504" => "portal",
                        "01157290" => "prison_door",
                        _ => panic!("unexpected object difference"),
                    };
                    let coord = |idx: usize| fields[idx].parse::<f64>().unwrap() as usize;
                    assert!(detail["objects"]
                        .as_array()
                        .unwrap()
                        .contains(&json!({"id":key,"col":coord(3),"row":coord(4)})));
                }
            }
            assert_eq!(detail["other_layers"], 0);
            assert_eq!(detail["front_only"], front);
            assert_eq!(detail["inner_only"], inner);
            assert_eq!(detail["both"], both);
            // Exercise the same cross-session comparison as the desktop
            // report using both independent material captures.
            {
                use crate::object_plan::Area;
                use crate::room_review::{Baseline, Outline, World};
                let [left, top, width, height] = bounds;
                let area = Area {
                    left,
                    top,
                    right: left + width - 1,
                    bottom: top + height - 1,
                };
                let objects = serde_json::from_value::<Vec<crate::object_plan::Anchor>>(
                    detail["objects"].clone(),
                )
                .unwrap();
                let materials = live
                    .iter()
                    .chain(cleared.iter())
                    .flat_map(|&(a, b)| [a, b])
                    .filter(|&n| n != u16::MAX)
                    .map(|id| (id, format!("type_{id}")))
                    .collect();
                let world = World {
                    width: 230,
                    height: 100,
                    materials,
                    tiles: live.clone(),
                    objects: objects.clone(),
                };
                let record = Baseline {
                    world: world.clone(),
                    label: "portal".into(),
                    outline: Outline {
                        area,
                        objects,
                        expected: serde_json::from_value(detail["expected"].clone()).unwrap(),
                    },
                };
                let empty = World {
                    tiles: cleared.clone(),
                    objects: vec![],
                    ..world
                };
                let review = record.compare(&empty).unwrap();
                let formation = record.compare_generation(&empty).unwrap();
                assert_eq!(formation.added, (front + inner + both * 2) as usize);
                assert_eq!(formation.layers.len(), formation.added);
                assert!(formation.layers.iter().all(|(_, _, old, _)| old.is_none()));
                assert_eq!(formation.added_objects.len(), 2);
                assert_eq!(
                    (
                        formation.unchanged,
                        formation.replaced,
                        formation.other_count,
                        formation.distant_count
                    ),
                    (0, 0, 0, 0)
                );
                assert!(formation.replay.roundtrip);
                assert_eq!(
                    (
                        formation.replay.remaining_layers,
                        formation.replay.remaining_objects
                    ),
                    (0, 0)
                );
                eprintln!(
                    "generation: {} tiles, {} new layers, {} paired anchors, 0 unrelated changes",
                    count,
                    formation.added,
                    formation.added_objects.len()
                );
                assert_eq!(
                    (
                        review.unchanged,
                        review.replaced,
                        review.other_count,
                        review.distant_count
                    ),
                    (0, 0, 0, 0)
                );
                assert_eq!(review.cleared, (front + inner + both * 2) as usize);
                assert_eq!(review.absent_objects.len(), 2);
            }
            // Independent ground truth: compare every layer of the entire map to the cleared snapshot.
            for (index, (&(a, b), &(c, d))) in live.iter().zip(&cleared).enumerate() {
                let (x, y) = (index % 230, index / 230);
                let actual = if (bounds[0]..bounds[0] + bounds[2]).contains(&x)
                    && (bounds[1]..bounds[1] + bounds[3]).contains(&y)
                {
                    detail["layers"][y - bounds[1]].as_str().unwrap().as_bytes()[x - bounds[0]]
                        - b'0'
                } else {
                    0
                };
                assert_eq!(
                    actual,
                    u8::from(a != c) + 2 * u8::from(b != d),
                    "{file} at {x},{y}"
                );
            }
            eprintln!(
                "portal: v{} {} cells {} layers, 2 objects, 0 extra, 0 missing",
                tpl.grid.version,
                count,
                front + inner + both * 2
            );
        }
        check_previews(&room, &ids);
    }
    fn check_previews(room: &PortalRoom, ids: &BTreeMap<u16, u16>) {
        let views = room.previews();
        assert_eq!(views.len(), 24);
        for (n, v) in views.iter().enumerate() {
            let width = v["width"].as_u64().unwrap() as usize;
            let mut map = vec![(EMPTY, EMPTY); width * room.height];
            for cell in v["cells"].as_array().unwrap() {
                let tr = |i: usize| cell[i].as_u64().map_or(EMPTY, |id| ids[&(id as u16)]);
                map[cell[0].as_u64().unwrap() as usize] = (tr(1), tr(2));
            }
            let markers = v["markers"].as_array().unwrap();
            let trimmed_height = (0..map.len())
                .rev()
                .find(|&p| map[p] != (EMPTY, EMPTY))
                .unwrap()
                / width
                + 1;
            assert_eq!(
                json!(room.variant_markers(n + 1, width, trimmed_height).unwrap()),
                v["markers"]
            );
            assert!(room.variant_markers(0, width, trimmed_height).is_none());
            assert!(room.variant_markers(25, width, trimmed_height).is_none());
            assert!(room
                .variant_markers(n + 1, width + 1, trimmed_height)
                .is_none());
            assert!(room
                .variant_markers(n + 1, width, trimmed_height - 1)
                .is_none());
            let hit = room.locate(&map, width, [0, 0, width, room.height], markers, ids);
            if markers.len() == 2 {
                let hit = hit.unwrap();
                let detail = &hit["template_match"];
                assert_eq!(detail["columns"], v["columns"]);
                assert_eq!(detail["variant"], n + 1);
                assert_eq!(detail["bounds"]["height"], room.height);
                assert_eq!(
                    detail["expected"].as_array().unwrap().len(),
                    v["cells"].as_array().unwrap().len()
                );
                for (entry, cell) in detail["expected"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .zip(v["cells"].as_array().unwrap())
                {
                    assert_eq!(entry[0], cell[0]);
                    for i in 1..=2 {
                        assert_eq!(
                            entry[i],
                            json!(cell[i].as_u64().map(|id| ids[&(id as u16)]))
                        );
                    }
                }
            } else {
                assert!(hit.is_none());
            }
        }
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn both_observed_rooms_match_the_cleared_map_layer_for_layer() {
        check_captures(&original());
        if let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") {
            let primal = fs::read(
                PathBuf::from(&data)
                    .parent()
                    .unwrap()
                    .join("Levels/primal_portal.map"),
            )
            .unwrap();
            let template = decode(&primal).unwrap();
            let room = PortalRoom::from_template(&template, &primal).unwrap();
            assert_eq!(room.height, 13);
            check_previews(&room, &template.names.keys().map(|id| (*id, *id)).collect());
            check_captures(
                &fs::read(
                    PathBuf::from(data)
                        .parent()
                        .unwrap()
                        .join("Levels/portal.map"),
                )
                .unwrap(),
            );
        }
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn cannot_claim_neighbors_or_fill_in_missing_tiles_and_objects() {
        let bytes = original();
        let tpl = decode(&bytes).unwrap();
        let room = PortalRoom::from_template(&tpl, &bytes).unwrap();
        let ids = resource_ids(
            &tpl,
            tpl.names.iter().map(|(&id, name)| (id, name.as_str())),
        );
        let mut map = tiles("reentry-20261026/map_tiles.bin");
        let mut objs = objects();
        let bounds = [107, 66, 18, 14];
        let run = |m: &[Tile], o: &[Value]| room.locate(m, 230, bounds, o, &ids);
        let clean = run(&map, &objs).unwrap();
        map[66 * 230 + 107] = (326, 329);
        map[67 * 230 + 119].1 = 326;
        map[69 * 230 + 111].0 = 999;
        objs.push(json!({"id":"other","col":119,"row":74}));
        let mixed = run(&map, &objs).unwrap();
        assert_eq!(mixed["mask"], clean["mask"]);
        assert_eq!(
            mixed["template_match"]["layers"],
            clean["template_match"]["layers"]
        );
        assert_eq!(mixed["template_match"]["other_layers"], 3);
        assert_eq!(
            mixed["template_match"]["objects"],
            clean["template_match"]["objects"]
        );
        assert!(run(&map, &objs[..1]).is_none());
        objs.push(objs[0].clone());
        assert!(run(&map, &objs).is_none());
        assert!(room
            .locate(&map, 230, [usize::MAX, 66, 18, 14], &objs, &ids)
            .is_none());
        assert!(run(&map[..100], &objs[..2]).is_none());
        map[66 * 230 + 117].0 = EMPTY;
        assert!(run(&map, &objs[..2]).is_none());
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn unsupported_segment_layout_and_ambiguous_resource_names_fail_closed() {
        let mut bytes = original();
        let tpl = decode(&bytes).unwrap();
        let names = resource_ids(&tpl, [(42, "wall_ancient"), (43, "WALL_ANCIENT")]);
        assert!(names.is_empty());
        let mut duplicate = decode(&bytes).unwrap();
        let name = duplicate.names.values().next().unwrap().clone();
        duplicate.names.insert(65534, name.to_ascii_uppercase());
        assert!(resource_ids(&duplicate, [(4, name.as_str())]).is_empty());
        let last = bytes.len() - 296;
        bytes[last] = 8;
        assert!(PortalRoom::from_template(&tpl, &bytes).is_none());
        bytes[last] = 9;
        bytes[last + 4] = 9;
        assert!(PortalRoom::from_template(&tpl, &bytes).is_none());
        assert!(PortalRoom::from_template(&tpl, &bytes[..64]).is_none());
    }
}
