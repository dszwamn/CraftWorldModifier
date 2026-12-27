//! Non-destructive attribution from registration, template anchors and supplied layers.
//! A full layer match is stronger than a candidate, but isn't an ownership record.
use ctw_structure::{
    portal_room::{resource_ids, PortalRoom},
    template::{decode, Template},
    template_objects::Marker,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

type Bounds = [usize; 4];
type Shape = (usize, usize);
type Tile = (u16, u16);

/// Recheck both layers of every registered region. Water, exploration and
/// unrelated cells outside the registrations do not invalidate the scan.
pub(super) fn unchanged_regions(
    records: &[Value],
    before: &[Tile],
    after: &[Tile],
    width: usize,
) -> bool {
    if width == 0 || before.is_empty() || before.len() != after.len() || before.len() % width != 0 {
        return false;
    }
    records.iter().all(|r| {
        let b = &r["candidate_bounds"];
        let [Some(x), Some(y), Some(w), Some(h)] = ["col", "row", "width", "height"]
            .map(|k| b[k].as_u64().and_then(|n| usize::try_from(n).ok()))
        else {
            return false;
        };
        w > 0
            && h > 0
            && x.checked_add(w).is_some_and(|v| v <= width)
            && y.checked_add(h).is_some_and(|v| v <= before.len() / width)
            && (y..y + h).all(|row| {
                let offset = row * width + x;
                before[offset..offset + w] == after[offset..offset + w]
            })
    })
}

fn registrations<'a>(
    row: &'a Value,
    records: &'a [Value],
) -> impl Iterator<Item = (u64, u64, Bounds)> + 'a {
    row["registry_members"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(move |member| {
            let index = member["index"].as_u64()?;
            let mut candidates = records.iter().filter(|r| r["record_index"] == index);
            let entry = candidates.next()?;
            let kind = entry["native_type"].as_u64()?;
            if candidates.next().is_some() || !matches!(kind, 0 | 1) {
                return None;
            }
            let b = &entry["candidate_bounds"];
            let read = |key: &str| usize::try_from(b[key].as_u64()?).ok();
            Some((
                index,
                kind,
                [read("col")?, read("row")?, read("width")?, read("height")?],
            ))
        })
}

pub(super) fn relevant(row: &Value) -> bool {
    row["occupancy_state"] != "exact"
        && row["occupancy_state"] != "template"
        && row["linked_objects"].is_array()
}

pub(super) fn catalog_matches(tpl: &Template, len: usize, entry: &Value) -> bool {
    let grid = &tpl.grid;
    entry["width"] == grid.width
        && entry["height"] == grid.height
        && entry["template_version"] == grid.version
        && entry["size"] == len
        && entry["bounds"] == json!(grid.bounds)
}

pub(super) fn add_markers(result: &mut Value, tpl: &Template, bytes: &[u8]) {
    match tpl.objects(bytes) {
        Ok(table) => {
            result["markers"] = json!(table.markers.iter().map(|m|json!({
                "id":m.id,"name":super::world_objects::display_name(&m.id),"col":m.col,"row":m.row
            })).collect::<Vec<_>>());
            result["marker_skipped"] = json!(table.skipped);
        }
        Err(error) => result["marker_error"] = json!(error),
    }
}

pub(super) fn checked_file(root: &Path, item: &Value) -> Option<(Template, Vec<u8>)> {
    let name = item["file"].as_str()?;
    if Path::new(name).file_name()?.to_str()? != name || !name.ends_with(".map") {
        return None;
    }
    let path = root.join(name);
    // The installed 300 × 400 schema_ww.map alone exceeds 2 MiB.
    // Continue to require the exact catalog length and cap the actual read.
    use std::io::Read;
    let file = fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    let length = meta.len();
    if !meta.is_file() || length > 4 * 1024 * 1024 || length != item["size"].as_u64()? {
        return None;
    }
    let mut bytes = Vec::with_capacity(length as usize);
    file.take(length + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != length {
        return None;
    }
    let tpl = decode(&bytes).ok()?;
    catalog_matches(&tpl, bytes.len(), item).then_some((tpl, bytes))
}

struct Fixed<'a> {
    item: &'a Value,
    tpl: Template,
    anchors: Vec<Marker>,
    unresolved: usize,
}

impl Fixed<'_> {
    fn numbered_grotto(&self) -> bool {
        self.item["file"]
            .as_str()
            .and_then(|n| n.strip_prefix("grotto"))
            .and_then(|n| n.strip_suffix(".map"))
            .is_some_and(|n| n.len() == 2 && n.bytes().all(|b| b.is_ascii_digit()))
    }
    fn accepts(&self, kind: u64) -> bool {
        self.unresolved == 0 && self.family(kind)
    }
    fn family(&self, kind: u64) -> bool {
        // Type 1 can overlap a type 0 portal. Only consider a known cave
        // template family whose own anchors confirm it is a cave.
        let cave = self.item["file"]
            .as_str()
            .is_some_and(|f| f.starts_with("stone_eater_room_"));
        match kind {
            0 => !cave && !self.numbered_grotto(),
            1 => {
                cave && !self.anchors.is_empty()
                    && self
                        .anchors
                        .iter()
                        .all(|m| super::world_objects::cave_anchor(&m.id))
            }
            _ => false,
        }
    }
    /// A plain numbered grotto can corroborate layers in a type-1
    /// registration. It never supplies an anchor or an actionable mask.
    fn diagnostic(&self, kind: u64) -> bool {
        self.accepts(kind)
            || (kind == 1 && self.unresolved > 0 && self.family(kind))
            || (kind == 1 && self.anchors.is_empty() && self.numbered_grotto())
    }
    fn pair(&self, objects: &[Value], index: u64, bounds: Bounds) -> Option<Value> {
        let [x, y, w, h] = bounds;
        if self.unresolved != 0 || self.anchors.is_empty() {
            return None;
        }
        let mut paired = Vec::new();
        for m in &self.anchors {
            let mut same = objects
                .iter()
                .filter(|o| o["id"] == m.id && o["col"] == x + m.col && o["row"] == y + m.row);
            let o = same.next()?;
            if same.next().is_some() {
                return None;
            }
            paired.push(json!({"id":m.id,"col":x+m.col,"row":y+m.row,
                "name":o["name"].as_str().map(str::to_owned).unwrap_or_else(||super::world_objects::display_name(&m.id))}));
        }
        Some(
            json!({"kind":"fixed","file":self.item["file"],"name":self.item["name"],
            "record_index":index,"objects":paired,"bounds":{"col":x,"row":y,"width":w,"height":h}}),
        )
    }
}

struct Segmented {
    file: &'static str,
    names: BTreeMap<u16, String>,
    room: PortalRoom,
    ids: BTreeMap<u16, u16>,
}

#[derive(Default)]
struct Index<'a> {
    fixed: BTreeMap<Shape, Vec<Fixed<'a>>>,
    segments: Vec<Segmented>,
    incomplete: BTreeSet<Shape>,
    missing_portals: BTreeSet<&'static str>,
    problems: BTreeSet<String>,
}

const PORTALS: [(&str, &str); 2] = [
    ("portal", "portal.map"),
    ("primal_portal", "primal_portal.map"),
];
fn has_pair(objects: &[Value], id: &str) -> bool {
    [id, "prison_door"]
        .iter()
        .all(|name| objects.iter().any(|o| o["id"] == *name))
}

/// A display region can merge several registrations. Only compare cells in
/// this particular registration, and never infer that a nearby object moved.
fn compare_objects(anchors: &[Marker], objects: &[Value], bounds: Bounds) -> Option<Value> {
    const LIMIT: usize = 32;
    let [x, y, w, h] = bounds;
    let right = x.checked_add(w)?;
    let bottom = y.checked_add(h)?;
    let mut expected = BTreeSet::new();
    for m in anchors {
        if m.col >= w || m.row >= h || !expected.insert((m.id.as_str(), x + m.col, y + m.row)) {
            return None;
        }
    }
    let ids: BTreeSet<_> = expected.iter().map(|a| a.0).collect();
    let mut present = BTreeMap::new();
    for o in objects {
        let col = usize::try_from(o["col"].as_u64()?).ok()?;
        let row = usize::try_from(o["row"].as_u64()?).ok()?;
        if (x..right).contains(&col) && (y..bottom).contains(&row) {
            let id = o["id"].as_str().filter(|s| !s.is_empty())?;
            *present.entry((id, col, row)).or_insert(0usize) += 1;
        }
    }
    let mut details = Vec::new();
    let mut detail = |(id, col, row): (&str, usize, usize), state: &str, count: usize| {
        if details.len() < LIMIT {
            details.push(
                json!({"id":id,"name":super::world_objects::display_name(id),
                "col":col,"row":row,"state":state,"count":count}),
            );
        }
    };
    let mut matched = 0;
    let mut missing = 0;
    let mut duplicates = 0;
    let mut duplicate_objects = 0;
    // Always show conflicts before confirmations. Keep every count even if
    // the table is too large to send in full.
    for &key in &expected {
        match present.get(&key).copied().unwrap_or_default() {
            0 => {
                missing += 1;
                detail(key, "missing", 0);
            }
            1 => matched += 1,
            n => {
                duplicates += 1;
                duplicate_objects += n;
                detail(key, "duplicate", n);
            }
        }
    }
    let mut elsewhere = 0;
    let mut other = 0;
    for (&key, &count) in &present {
        if !expected.contains(&key) && ids.contains(key.0) {
            elsewhere += count;
            detail(key, "elsewhere", count);
        }
    }
    for &key in &expected {
        if present.get(&key) == Some(&1) {
            detail(key, "matched", 1);
        }
    }
    for (&key, &count) in &present {
        if !ids.contains(key.0) {
            other += count;
            detail(key, "other", count);
        }
    }
    let locations = present.len() + missing;
    Some(
        json!({"expected":expected.len(),"matched":matched,"missing":missing,
        "duplicates":duplicates,"duplicate_objects":duplicate_objects,
        "elsewhere":elsewhere,"other":other,"locations":locations,"details":details}),
    )
}

impl<'a> Index<'a> {
    fn load(
        rows: &[Value],
        records: &[Value],
        levels: &Path,
        resources: &[(u16, &str)],
        catalog: &'a [Value],
    ) -> Self {
        let mut index = Self::default();
        let mut needed = BTreeSet::new();
        let mut inspect_variants = false;
        for row in rows.iter().filter(|r| relevant(r)) {
            for (_, kind, [_, _, w, h]) in registrations(row, records) {
                inspect_variants |= kind == 0 && (18..=23).contains(&w) && (11..=14).contains(&h);
                needed.insert((w, h));
            }
            for (id, _) in PORTALS {
                if !resources.is_empty() && has_pair(row["linked_objects"].as_array().unwrap(), id)
                {
                    index.missing_portals.insert(id);
                }
            }
        }
        for entry in catalog {
            if let Some(&(id, file)) = PORTALS.iter().find(|(_, file)| entry["file"] == *file) {
                if !index.missing_portals.contains(id)
                    && (!inspect_variants || resources.is_empty())
                {
                    continue;
                }
                let problem = if let Some((tpl, bytes)) = checked_file(levels, entry) {
                    if let Some(room) = PortalRoom::from_template(&tpl, &bytes) {
                        let ids = resource_ids(&tpl, resources.iter().copied());
                        if !ids.is_empty() {
                            index.segments.push(Segmented {
                                room,
                                ids,
                                file,
                                names: tpl.names,
                            });
                            index.missing_portals.remove(id);
                            continue;
                        }
                        "无法关联当前资源"
                    } else {
                        "组合或锚点不匹配"
                    }
                } else {
                    "文件或目录不匹配"
                };
                index.problems.insert(format!("{id}.map {problem}"));
                continue;
            }
            let Ok([l, t, r, b]) = serde_json::from_value::<[usize; 4]>(entry["bounds"].clone())
            else {
                continue;
            };
            let shape = (r - l + 1, b - t + 1);
            if !needed.contains(&shape) {
                continue;
            }
            let name = entry["file"].as_str().unwrap_or("未知模板");
            let Some((tpl, bytes)) = checked_file(levels, entry) else {
                index.problems.insert(format!("{name} 文件或目录不匹配"));
                index.incomplete.insert(shape);
                continue;
            };
            let Ok(table) = tpl.objects(&bytes) else {
                index.problems.insert(format!("{name} 对象表不可读"));
                index.incomplete.insert(shape);
                continue;
            };
            let plain = table.skipped == 0 && table.segment_count == 0 && table.markers.is_empty();
            let anchors = table
                .fixed_markers(&tpl)
                .or_else(|| plain.then(Vec::new))
                .or_else(|| {
                    if table.skipped > 0 && name.starts_with("stone_eater_room_") {
                        table.aligned_markers(&tpl)
                    } else {
                        None
                    }
                });
            if let Some(anchors) = anchors {
                index.fixed.entry(shape).or_default().push(Fixed {
                    item: entry,
                    tpl,
                    anchors,
                    unresolved: table.skipped,
                });
            }
        }
        index
    }

    /// Diagnostic rows are display only. Neither a close match nor a complete
    /// layer match without unique anchors qualifies for the confirmed path.
    fn suggestions(
        &self,
        row: &Value,
        records: &[Value],
        tiles: &[Tile],
        width: usize,
        resources: &[(u16, &str)],
    ) -> Vec<Value> {
        if resources.is_empty() {
            return vec![];
        }
        let Some(objects) = row["linked_objects"].as_array() else {
            return vec![];
        };
        let mut reviews = Vec::new();
        for (record, kind, bounds) in registrations(row, records) {
            let [x, y, w, h] = bounds;
            if self.incomplete.contains(&(w, h)) {
                continue;
            }
            let mut add =
                |file: &str,
                 variant: Option<usize>,
                 names: &BTreeMap<u16, String>,
                 markers: &[Marker],
                 unresolved: usize,
                 comparison: ctw_structure::layer_review::Comparison| {
                    let Some(mut object_review) = compare_objects(markers, objects, bounds) else {
                        return;
                    };
                    if unresolved > 0 {
                        object_review["unresolved"] = json!(unresolved);
                    }
                    let differences = comparison
                        .differences
                        .iter()
                        .map(|d| {
                            let actual = d.actual.map(|id| {
                                resources
                                    .iter()
                                    .find(|r| r.0 == id)
                                    .map(|r| r.1.to_owned())
                                    .unwrap_or_else(|| format!("#{id}"))
                            });
                            json!({"col":d.col,"row":d.row,"layer":if d.inner{"inner"}else{"front"},
                        "expected":names.get(&d.expected),"actual":actual,"actual_id":d.actual})
                        })
                        .collect::<Vec<_>>();
                    reviews.push(json!({"file":file,"record_index":record,"variant":variant,
                    "bounds":{"col":x,"row":y,"width":w,"height":h},
                    "drawing":comparison.drawing,"shared_extras":comparison.shared_extras,
                    "gap_extras":comparison.gap_extras,
                    "object_review":object_review,
                    "matched":comparison.matched(),"total":comparison.total,"differences":differences}));
                };
            for segment in self.segments.iter().filter(|_| kind == 0) {
                for (variant, comparison) in
                    segment
                        .room
                        .compare_variants(tiles, width, bounds, &segment.ids)
                {
                    if let Some(anchors) = segment.room.variant_markers(variant, w, h) {
                        add(
                            segment.file,
                            Some(variant),
                            &segment.names,
                            &anchors,
                            0,
                            comparison,
                        );
                    }
                }
            }
            for fixed in self
                .fixed
                .get(&(w, h))
                .into_iter()
                .flatten()
                .filter(|f| f.diagnostic(kind))
            {
                let ids = resource_ids(&fixed.tpl, resources.iter().copied());
                if let Some(comparison) = fixed.tpl.compare_fixed(tiles, width, bounds, &ids) {
                    add(
                        fixed.item["file"].as_str().unwrap(),
                        None,
                        &fixed.tpl.names,
                        &fixed.anchors,
                        fixed.unresolved,
                        comparison,
                    );
                }
            }
        }
        reviews.sort_by_key(|entry| entry["differences"].as_array().unwrap().len());
        reviews
    }

    // A union of overlapping registrations is not a template-sized rectangle.
    // Consider every member and decline ties, even for identical templates.
    fn find(
        &self,
        row: &Value,
        records: &[Value],
        tiles: &[Tile],
        width: usize,
        resources: &[(u16, &str)],
    ) -> Option<Value> {
        let objects = row["linked_objects"].as_array()?;
        if self.missing_portals.iter().any(|id| has_pair(objects, id)) {
            return None;
        }
        let mut hit = None;
        let mut evidence = None;
        let mut ambiguous = false;
        for (record, kind, bounds) in registrations(row, records) {
            let [x, y, w, h] = bounds;
            if self.incomplete.contains(&(w, h)) {
                return None;
            }
            if x.checked_add(w)? > width || y.checked_add(h)? > tiles.len() / width {
                continue;
            }
            for segment in self.segments.iter().filter(|_| kind == 0) {
                if let Some(mut result) =
                    segment
                        .room
                        .locate(tiles, width, bounds, objects, &segment.ids)
                {
                    if hit.is_some() {
                        return None;
                    }
                    result["template_match"]["record_index"] = json!(record);
                    hit = Some(result);
                }
            }
            for fixed in self.fixed.get(&(w, h)).into_iter().flatten() {
                if !fixed.accepts(kind) {
                    continue;
                }
                let Some(pair) = fixed.pair(objects, record, bounds) else {
                    continue;
                };
                let ids = resource_ids(&fixed.tpl, resources.iter().copied());
                if let Some(mut result) = fixed.tpl.fixed_layers(tiles, width, bounds, &ids) {
                    if hit.is_some() {
                        return None;
                    }
                    result["mask_source"] = json!("fixed-template");
                    result["name"] = if kind == 1 {
                        let no = pair["file"]
                            .as_str()
                            .and_then(|v| v.strip_prefix("stone_eater_room_"))
                            .and_then(|v| v.strip_suffix(".map"))
                            .unwrap_or_default();
                        json!(format!("食石兽房间 {no}"))
                    } else {
                        pair["name"].clone()
                    };
                    result["focus_col"] = pair["objects"][0]["col"].clone();
                    result["focus_row"] = pair["objects"][0]["row"].clone();
                    result["template_match"]
                        .as_object_mut()?
                        .extend(pair.as_object()?.clone());
                    hit = Some(result);
                } else if evidence.replace(pair).is_some() {
                    ambiguous = true;
                }
            }
        }
        hit.or_else(|| {
            evidence
                .filter(|_| !ambiguous)
                .map(|pair| json!({"object_candidate":pair,"can_delete":false}))
        })
    }
}

pub(super) fn refine(
    rows: &mut [Value],
    records: &[Value],
    tiles: &[Tile],
    width: usize,
    levels: &Path,
    resources: &[(u16, &str)],
    catalog: &[Value],
) -> Result<usize, String> {
    if width == 0 || tiles.len() % width != 0 || tiles.is_empty() {
        return Err("地图图层不完整".into());
    }
    let index = Index::load(rows, records, levels, resources, catalog);
    let mut matched = 0;
    for row in rows.iter_mut().filter(|r| relevant(r)) {
        // A previously ambiguous registration may now match one template, or
        // lose its anchors entirely. Never carry suggestions across refinements.
        let fields = row.as_object_mut().unwrap();
        fields.remove("object_candidate");
        fields.remove("layer_candidates");
        if let Some(Value::Object(hit)) = index.find(row, records, tiles, width, resources) {
            matched += usize::from(hit.contains_key("template_match"));
            row.as_object_mut().unwrap().extend(hit);
        }
        if row["template_match"].is_null() {
            let reviews = index.suggestions(row, records, tiles, width, resources);
            if !reviews.is_empty() {
                row["layer_candidates"] = json!(reviews);
                row["can_delete"] = json!(false);
            }
        }
    }
    let missing = index.incomplete.len() + index.missing_portals.len();
    if missing > 0 {
        let reason = index
            .problems
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join("，");
        return Err(format!(
            "有 {missing} 组本机模板未通过核对，相关区域已跳过。{reason}"
        ));
    }
    Ok(matched)
}

#[cfg(test)]
mod tests {
    use super::*;
    const EMPTY: Tile = (u16::MAX, u16::MAX);

    #[test]
    fn configured_cave_family_checks_every_anchor_and_layer_including_fifth_part() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let data = Path::new(&data);
        let levels = data.parent().unwrap().join("Levels");
        let xml = std::fs::read_to_string(data.join("items_7.xml")).unwrap();
        let doc = roxmltree::Document::parse(&xml).unwrap();
        let declared: BTreeSet<_> = doc
            .descendants()
            .filter(|v| v.has_tag_name("item"))
            .filter_map(|v| v.attribute("name"))
            .filter(|name| name.starts_with("stone_eater_cave"))
            .collect();
        assert_eq!(declared.len(), 6);
        assert!(declared
            .iter()
            .all(|name| crate::world_objects::cave_anchor(name)));
        let catalog = crate::get_structure_catalog();
        let rows = catalog["rows"].as_array().unwrap();
        let mut totals = [0usize; 6];
        for item in rows
            .iter()
            .filter(|e| e["file"].as_str().unwrap().starts_with("stone_eater_room_"))
        {
            let (tpl, bytes) = checked_file(&levels, item).unwrap();
            let table = tpl.objects(&bytes).unwrap();
            let marks = table.aligned_markers(&tpl).unwrap();
            assert!(marks.iter().all(|m| declared.contains(m.id.as_str())));
            let [left, top, right, bottom] = tpl.grid.bounds.map(|n| n as usize);
            let (w, h) = (right - left + 1, bottom - top + 1);
            let records = [json!({"record_index":0,"native_type":1,
                "candidate_bounds":{"col":1,"row":2,"width":w,"height":h}})];
            let mut map = vec![EMPTY; (w + 2) * (h + 4)];
            for &(n, a, b) in &tpl.cells {
                let col = (n % tpl.grid.width) as usize - left + 1;
                let row = (n / tpl.grid.width) as usize - top + 2;
                map[row * (w + 2) + col] = (a.unwrap_or(u16::MAX), b.unwrap_or(u16::MAX));
            }
            let names = tpl
                .names
                .iter()
                .map(|(&id, name)| (id, name.as_str()))
                .collect::<Vec<_>>();
            let objects: Vec<_> = marks
                .iter()
                .map(|m| json!({"id":m.id,"col":m.col+1,"row":m.row+2}))
                .collect();
            let run = |map: &[Tile], objects: &[Value]| {
                let mut regions =
                    [json!({"registry_members":[{"index":0}],"linked_objects":objects})];
                refine(&mut regions, &records, map, w + 2, &levels, &names, rows).unwrap();
                regions.into_iter().next().unwrap()
            };
            let found = run(&map, &objects);
            if table.skipped > 0 {
                assert!(table.fixed_markers(&tpl).is_none());
                assert!(found["template_match"].is_null() && found["object_candidate"].is_null());
                let candidate = &found["layer_candidates"][0];
                assert_eq!(candidate["file"], item["file"]);
                assert_eq!(candidate["object_review"]["matched"], marks.len());
                assert_eq!(candidate["object_review"]["unresolved"], table.skipped);
                assert_eq!(found["can_delete"], false);
                totals[4] += 1;
                totals[5] += table.skipped;
                continue;
            }
            assert_eq!(found["template_match"]["file"], item["file"]);
            assert_eq!(
                found["template_match"]["objects"].as_array().unwrap().len(),
                marks.len()
            );
            assert_eq!(found["can_delete"], false);
            totals[0] += 1;
            totals[1] += marks.len();
            let Some(i) = marks.iter().position(|m| m.id == "stone_eater_cave5") else {
                continue;
            };
            totals[2] += 1;
            totals[3] += marks.iter().filter(|m| m.id == "stone_eater_cave5").count();
            for case in 0..4 {
                let mut changed = objects.clone();
                match case {
                    0 => {
                        changed.remove(i);
                    }
                    1 => changed.push(changed[i].clone()),
                    2 => changed[i]["col"] = json!(marks[i].col + 2),
                    _ => changed[i]["id"] = json!("stone_eater_cave6"),
                }
                let near = run(&map, &changed);
                assert!(near["template_match"].is_null());
                assert_eq!(near["layer_candidates"][0]["file"], item["file"]);
                assert_eq!(near["can_delete"], false);
            }
            let occupied = map.iter().position(|&t| t != EMPTY).unwrap();
            map[occupied] = EMPTY;
            assert!(run(&map, &objects)["template_match"].is_null());
        }
        eprintln!("complete cave templates, anchors, layouts with fifth part, fifth parts, partial templates, invalid positions {totals:?}");
        assert_eq!((totals[0], totals[4], totals[5]), (17, 3, 7));
        assert!(totals[2] > 0);
    }

    #[test]
    fn numbered_caves_are_diagnostic_only_even_if_all_layers_match() {
        // Single resource and 60 occupied layers. Build the grid independently of
        // installed maps and use a different material number in the target.
        let mut bytes: Vec<_> = [629u32, 0, 0, 9, 5, 0, 0, 0, 1, 3, 6]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        bytes.extend_from_slice(b"stone\0");
        bytes.extend([0u32, 10, 6].into_iter().flat_map(u32::to_le_bytes));
        for _ in 0..60 {
            bytes.extend(
                [3u16, u16::MAX, u16::MAX]
                    .into_iter()
                    .flat_map(u16::to_le_bytes),
            );
            bytes.extend([0; 16]);
        }
        let row = json!({"registry_members":[{"index":3}],"linked_objects":[
            {"id":"tree","col":1,"row":1},{"id":"tree","col":1,"row":1}]});
        let record = |kind| json!({"record_index":3,"native_type":kind,"candidate_bounds":{"col":0,"row":0,"width":10,"height":6}});
        let resources = [(17, "stone")];
        let tiles = vec![(17, 5); 60];
        for file in [
            "grotto01.map",
            "grotto1.map",
            "grotto011.map",
            "grotto0a.map",
            "grotto01.map.bak",
            "xgrotto01.map",
            "grotto０１.map",
        ] {
            let item = json!({"file":file});
            let fixed = Fixed {
                item: &item,
                tpl: decode(&bytes).unwrap(),
                anchors: vec![],
                unresolved: 0,
            };
            let mut index = Index::default();
            index.fixed.insert((10, 6), vec![fixed]);
            let candidates = index.suggestions(&row, &[record(1)], &tiles, 10, &resources);
            assert_eq!(
                candidates.len(),
                usize::from(file == "grotto01.map"),
                "{file}"
            );
            assert!(index
                .find(&row, &[record(1)], &tiles, 10, &resources)
                .is_none());
            if file == "grotto01.map" {
                let review = &candidates[0];
                assert_eq!(review["matched"], 60);
                assert_eq!(review["drawing"], json!(vec!["+~".repeat(10); 6]));
                assert_eq!(review["shared_extras"], 60);
                assert_eq!(review["gap_extras"], 0);
                assert_eq!(review["object_review"]["expected"], 0);
                assert_eq!(review["object_review"]["other"], 2);
                assert!(review.get("mask").is_none() && review.get("template_key").is_none());
                for kind in [0, 2] {
                    assert!(index
                        .suggestions(&row, &[record(kind)], &tiles, 10, &resources)
                        .is_empty());
                }
                let mut partial = tiles.clone();
                partial[1] = EMPTY;
                assert_eq!(
                    index.suggestions(&row, &[record(1)], &partial, 10, &resources)[0]["matched"],
                    59
                );
                partial[..4].fill(EMPTY);
                assert!(index
                    .suggestions(&row, &[record(1)], &partial, 10, &resources)
                    .is_empty());
                index.fixed.get_mut(&(10, 6)).unwrap()[0]
                    .anchors
                    .push(Marker {
                        id: "tree".into(),
                        col: 1,
                        row: 1,
                    });
                for kind in [0, 1] {
                    assert!(index
                        .suggestions(&row, &[record(kind)], &tiles, 10, &resources)
                        .is_empty());
                    assert!(index
                        .find(&row, &[record(kind)], &tiles, 10, &resources)
                        .is_none());
                }
            }
        }
    }

    #[test]
    fn candidate_objects_only_compare_the_individual_registration() {
        let marker = |col| Marker {
            id: "door".into(),
            col,
            row: 1,
        };
        let anchors = [marker(0), marker(1), marker(2)];
        let door = |col| json!({"id":"door","col":col,"row":21,"instance_key":"private","address":"hidden"});
        let mut objects = vec![
            door(12),
            door(11),
            door(11),
            door(14),
            door(9),
            door(15),
            json!({"id":"shop","col":10,"row":21}),
            json!({"id":"shop","col":12,"row":22}),
        ];
        let b = [10, 20, 5, 2];
        let review = compare_objects(&anchors, &objects, b).unwrap();
        for (field, n) in [
            ("expected", 3),
            ("matched", 1),
            ("missing", 1),
            ("duplicates", 1),
            ("duplicate_objects", 2),
            ("elsewhere", 1),
            ("other", 1),
            ("locations", 5),
        ] {
            assert_eq!(review[field], n, "{field}");
        }
        assert_eq!(review["details"][0]["state"], "missing");
        assert_eq!(review["details"][1]["count"], 2);
        assert_eq!(review["details"][2]["col"], 14);
        assert!(!review.to_string().contains("instance_key"));
        assert!(!review.to_string().contains("address"));
        objects.reverse();
        assert_eq!(compare_objects(&anchors, &objects, b).unwrap(), review);
        assert!(compare_objects(&[marker(0), marker(0)], &objects, b).is_none());
        assert!(compare_objects(&[marker(5)], &objects, b).is_none());
        assert!(compare_objects(&anchors, &objects, [usize::MAX, 0, 5, 2]).is_none());
        let no_anchors = compare_objects(&[], &objects, b).unwrap();
        assert_eq!(no_anchors["other"], 5);
        assert_eq!(no_anchors["expected"], 0);
    }

    #[test]
    fn candidate_review_preserves_counts_and_prioritizes_missing_objects() {
        let anchors: Vec<_> = (0..70)
            .map(|col| Marker {
                id: "gate".into(),
                col,
                row: 0,
            })
            .collect();
        let objects: Vec<_> = (0..68)
            .map(|col| json!({"id":"gate","col":col,"row":0}))
            .collect();
        let r = compare_objects(&anchors, &objects, [0, 0, 70, 1]).unwrap();
        assert_eq!(r["matched"], 68);
        assert_eq!(r["missing"], 2);
        assert_eq!(r["locations"], 70);
        assert_eq!(r["details"].as_array().unwrap().len(), 32);
        assert_eq!(r["details"][0]["col"], 68);
        assert_eq!(r["details"][1]["col"], 69);
    }

    #[test]
    fn registered_layers_are_rechecked_even_for_template_holes() {
        let before = vec![EMPTY; 12];
        let records = [json!({"candidate_bounds":{"col":1,"row":1,"width":3,"height":2}})];
        let mut after = before.clone();
        after[4] = (15, 16);
        assert!(unchanged_regions(&records, &before, &after, 4));
        after[11] = (u16::MAX, 0);
        assert!(!unchanged_regions(&records, &before, &after, 4));
        assert!(!unchanged_regions(&records, &before, &before[..10], 4));
        assert!(!unchanged_regions(&records, &before, &before, 3));
        assert!(!unchanged_regions(&[json!({})], &before, &before, 4));
    }

    fn history(name: &str) -> (Vec<Value>, Vec<Value>) {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../backups/structure-location-20261026/new-save-20261027")
            .join(name);
        let data: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let objects = data["known_objects"]
            .as_array()
            .or_else(|| data["objects"]["data"].as_array())
            .unwrap();
        (data["records"].as_array().unwrap().clone(), objects.clone())
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn historical_objects_alone_do_not_establish_layers() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = Path::new(&data).parent().unwrap().join("Levels");
        let catalog = crate::get_structure_catalog();
        let catalog = catalog["rows"].as_array().unwrap();
        for (file, expected) in [
            (
                "pre-delete-scan.json",
                vec![
                    (4, "ancient_room_010.map"),
                    (5, "room_mine_74.map"),
                    (6, "ancient_room_065.map"),
                ],
            ),
            (
                "acceptance-before-delete-20261027.json",
                vec![(4, "ancient_room_070.map"), (5, "ancient_room_032.map")],
            ),
        ] {
            let (records, objects) = history(file);
            let (mut rows, _) = ctw_structure::display_regions(&records, &objects, &[]).unwrap();
            let original = rows.clone();
            // The historical scans contain estimates and objects but no two-layer dump.
            assert_eq!(
                refine(
                    &mut rows,
                    &records,
                    &vec![EMPTY; 23000],
                    230,
                    &levels,
                    &[],
                    catalog
                )
                .unwrap(),
                0
            );
            let mut candidates = Vec::new();
            for (before, row) in original.iter().zip(&rows) {
                assert_eq!(row["mask"], before["mask"]);
                assert_eq!(row["occupancy_state"], before["occupancy_state"]);
                assert!(row["template_match"].is_null());
                if let Some(pair) = row.get("object_candidate") {
                    assert_eq!(row["can_delete"], false);
                    candidates.push((
                        pair["record_index"].as_u64().unwrap(),
                        pair["file"].as_str().unwrap(),
                    ));
                }
            }
            candidates.sort_unstable();
            eprintln!("history: {file} {candidates:?}");
            assert_eq!(candidates, expected);
        }
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn fixed_room_with_synthetic_layers_and_historical_anchors() {
        let Some(data) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let levels = Path::new(&data).parent().unwrap().join("Levels");
        let catalog = crate::get_structure_catalog();
        let catalog = catalog["rows"].as_array().unwrap();
        let (records, mut objects) = history("pre-delete-scan.json");
        let records = &records[4..5];
        let name = "ancient_room_010.map";
        let entry = catalog.iter().find(|v| v["file"] == name).unwrap();
        let (tpl, bytes) = checked_file(&levels, entry).unwrap();
        let [x, y, _, _] = tpl.grid.bounds;
        let map_id = |n: u16| 60000 - n;
        let resources: Vec<_> = tpl
            .names
            .iter()
            .map(|(&id, name)| (map_id(id), name.as_str()))
            .collect();
        let mut tiles = vec![EMPTY; 23000];
        let mut cells = BTreeSet::new();
        for &(i, a, b) in &tpl.cells {
            let col = 136 + (i % tpl.grid.width - x) as usize;
            let row = 54 + (i / tpl.grid.width - y) as usize;
            tiles[row * 230 + col] = (
                a.map(map_id).unwrap_or(u16::MAX),
                b.map(map_id).unwrap_or(u16::MAX),
            );
            cells.insert((col as i64, row as i64));
        }
        let within = || (54..60).flat_map(|r| (136..150).map(move |c| r * 230 + c));
        let hole = within().find(|&i| tiles[i] == EMPTY).unwrap();
        tiles[hole] = (511, 512);
        let single = within()
            .find(|&i| (tiles[i].0 == u16::MAX) ^ (tiles[i].1 == u16::MAX))
            .unwrap();
        if tiles[single].0 == u16::MAX {
            tiles[single].0 = 513;
        } else {
            tiles[single].1 = 513;
        }
        objects.push(json!({"id":"tree","name":"树","col":hole%230,"row":hole/230}));
        let (rows, _) = ctw_structure::display_regions(records, &objects, &[]).unwrap();
        assert_eq!(rows.len(), 1);
        let run = |row: &Value, tiles: &[Tile], resources: &[(u16, &str)], catalog: &[Value]| {
            let mut out = vec![row.clone()];
            refine(&mut out, records, tiles, 230, &levels, resources, catalog).unwrap();
            out.remove(0)
        };
        let row = &rows[0];
        let hit = run(row, &tiles, &resources, catalog);
        assert_eq!(hit["template_match"]["file"], name);
        assert_eq!(hit["template_match"]["other_layers"], 3);
        assert_eq!(
            hit["template_match"]["objects"].as_array().unwrap().len(),
            2
        );
        assert_eq!(hit["linked_objects"].as_array().unwrap().len(), 3);
        assert_eq!(hit["can_delete"], false);
        assert!(!ctw_structure::exact_mask(&hit));
        assert_eq!(ctw_structure::mask_cells(&hit), cells);
        eprintln!("layers: {} cells, 3 other layers, 2 anchors", cells.len());
        let mut changed = tiles.clone();
        changed[single] = EMPTY;
        let candidate = run(row, &changed, &resources, catalog);
        assert!(candidate["template_match"].is_null());
        assert_eq!(candidate["object_candidate"]["file"], name);
        let confirmed = run(&candidate, &tiles, &resources, catalog);
        assert_eq!(confirmed, hit);
        let no_records = run(&candidate, &tiles, &resources, &[]);
        assert!(no_records["object_candidate"].is_null());
        assert!(no_records["layer_candidates"].is_null());
        assert!(no_records["template_match"].is_null());
        assert_eq!(no_records["mask"], row["mask"]);
        let mut double = resources.clone();
        double.extend_from_slice(&resources);
        assert!(run(row, &tiles, &double, catalog)["template_match"].is_null());
        for action in ["missing", "duplicate", "moved", "exact", "unknown"] {
            let mut bad = row.clone();
            let objects = bad["linked_objects"].as_array_mut().unwrap();
            let i = objects
                .iter()
                .position(|o| o["id"] == "prison_door")
                .unwrap();
            match action {
                "missing" => {
                    objects.remove(i);
                }
                "duplicate" => objects.push(objects[i].clone()),
                "moved" => objects[i]["row"] = json!(57),
                "exact" => bad["occupancy_state"] = json!("exact"),
                _ => bad["registry_members"][0]["index"] = json!(44),
            }
            let result = run(&bad, &tiles, &resources, catalog);
            if matches!(action, "missing" | "duplicate" | "moved") {
                let review = &result["layer_candidates"][0]["object_review"];
                assert_eq!(review["matched"], 1);
                assert_eq!(review["missing"], usize::from(action != "duplicate"));
                assert_eq!(review["duplicates"], usize::from(action == "duplicate"));
                assert_eq!(review["elsewhere"], usize::from(action == "moved"));
                assert_eq!(review["other"], 1);
                assert_eq!(result["layer_candidates"][0]["file"], name);
                assert_eq!(result["layer_candidates"][0]["differences"], json!([]));
                assert_eq!(result["occupancy_state"], row["occupancy_state"]);
                assert_eq!(result["mask"], row["mask"]);
                assert_eq!(result["can_delete"], false);
            }
            assert!(
                result["template_match"].is_null() && result["object_candidate"].is_null(),
                "{action}"
            );
        }
        let twins = [entry.clone(), entry.clone()];
        for data in [&tiles, &changed] {
            let tie = run(row, data, &resources, &twins);
            assert!(tie["template_match"].is_null() && tie["object_candidate"].is_null());
        }
        let mut incomplete = twins;
        incomplete[1]["size"] = json!(1);
        let mut regions = rows.clone();
        assert!(refine(
            &mut regions,
            records,
            &tiles,
            230,
            &levels,
            &resources,
            &incomplete
        )
        .is_err());
        assert_eq!(regions, rows);
        if std::env::var_os("CTW_UI_FIXTURES").is_some() {
            let mut preview = json!({"ok":true,"file":name,"width":tpl.grid.width,"height":tpl.grid.height,"cells":tpl.cells,
           "resources":tpl.names.iter().map(|(id,n)|(id.to_string(),json!({"id":n}))).collect::<serde_json::Map<_,_>>()});
            add_markers(&mut preview, &tpl, &bytes);
            println!(
                "CTW_FIXED={}",
                json!({"entry":entry,"hit":hit,"candidate":candidate,"preview":preview,"tiles":within().map(|i|(i,tiles[i])).collect::<Vec<_>>() })
            );
        }
    }
}
