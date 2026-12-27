//! An exact portal can cover a numbered, object-free grotto. Explain each
//! side of the intersection using the installed second template and the
//! surviving exterior. Never replace missing cave tiles or infer ownership.
//! The result is usable only by an explicitly selected offline joint copy.
use super::{digest, room_templates, Observation, Result};
use ctw_structure::{
    grid_edit::{
        generation::Scope,
        room::{select_picked_layers, LayerSelection},
    },
    object_plan::{Anchor, Area},
    room_review::Baseline,
    save_objects::Room,
    template::Template,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

#[cfg(test)]
mod tests;

#[derive(Serialize, Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Evidence {
    registration: usize,
    file: String,
    template_sha256: String,
    portal_key: String,
    area: Area,
    // Two characters per cell, front then inner. 'p' is portal only, 'd'
    // different material, 'g' surviving grotto, 'e' absent grotto, '.' neither.
    drawing: Vec<String>,
    displaced: usize,
    portal_only: usize,
    retained: usize,
    exterior: usize,
    absent: usize,
    grotto_layers: usize,
    can_delete: bool,
    ownership_confirmed: bool,
    revision: String,
}

impl Evidence {
    fn fingerprint(&self) -> Option<String> {
        Some(digest(
            &serde_json::to_vec(&("ctw-portal-grotto/1", self)).ok()?,
        ))
    }

    // Use only with the rechecked project. The cave may extend well beyond
    // the portal's one-cell border. Its surviving sides are a second filter,
    // not extra targets or additional changes.
    pub(crate) fn retained_sides(
        mut self,
        key: &str,
        width: usize,
        height: usize,
    ) -> Option<Vec<(usize, usize)>> {
        let rev = std::mem::take(&mut self.revision);
        let a = self.area;
        if self.fingerprint()? != rev
            || self.portal_key != key
            || self.can_delete
            || self.ownership_confirmed
            || a.right >= width
            || a.bottom >= height
            || a.left > a.right
            || a.top > a.bottom
            || self.drawing.len() != a.bottom - a.top + 1
            || self.retained < 50
        {
            return None;
        }
        let mut points = Vec::new();
        for (dy, line) in self.drawing.iter().enumerate() {
            if line.len() != 2 * (a.right - a.left + 1) {
                return None;
            }
            for (dx, v) in line.bytes().enumerate() {
                if v == b'g' {
                    points.push(((dy + a.top) * width + a.left + dx / 2, dx % 2));
                }
            }
        }
        (points.len() == self.retained).then_some(points)
    }
}

pub(crate) struct Separation<'a> {
    pub(crate) evidence: Evidence,
    basis: &'a Baseline,
    rooms: &'a [Room],
    index: usize,
}

fn inside(a: Area, x: usize, y: usize) -> bool {
    (a.left..=a.right).contains(&x) && (a.top..=a.bottom).contains(&y)
}
fn touches(a: Area, b: Area) -> bool {
    a.left <= b.right && b.left <= a.right && a.top <= b.bottom && b.top <= a.bottom
}

fn other(rooms: &[Room], index: usize, bounds: Area) -> Option<usize> {
    let selected = rooms.get(index)?;
    if selected.kind != 0 || selected.area != bounds || rooms.len() > 512 {
        return None;
    }
    let mut neighbours = rooms
        .iter()
        .enumerate()
        .filter(|(i, r)| *i != index && touches(r.area, bounds));
    let (peer, cave) = neighbours.next()?;
    if cave.kind != 1
        || neighbours.next().is_some()
        || rooms
            .iter()
            .enumerate()
            .any(|(i, r)| i != peer && i != index && touches(r.area, cave.area))
    {
        return None;
    }
    Some(peer)
}

fn numbered(name: &str) -> bool {
    name.strip_prefix("grotto")
        .and_then(|v| v.strip_suffix(".map"))
        .is_some_and(|n| n.len() == 2 && n.bytes().all(|v| v.is_ascii_digit()))
}

fn only_template<'a>(rows: &'a [Value], area: Area) -> Option<&'a Value> {
    let size = [
        area.right.checked_sub(area.left)?,
        area.bottom.checked_sub(area.top)?,
    ];
    let mut matched = None;
    for row in rows {
        let [l, t, r, b] = serde_json::from_value::<[usize; 4]>(row["bounds"].clone()).ok()?;
        if [r.checked_sub(l)?, b.checked_sub(t)?] == size && matched.replace(row).is_some() {
            return None;
        }
    }
    matched.filter(|r| r["file"].as_str().is_some_and(numbered))
}

fn classify(
    basis: &Baseline,
    peer: usize,
    area: Area,
    key: &str,
    name: &str,
    tpl: &Template,
    bytes: &[u8],
) -> Option<Evidence> {
    basis.validate().ok()?;
    let world = &basis.world;
    let target = basis.outline.area;
    let tw = target.right - target.left + 1;
    let pw = area.right.checked_sub(area.left)? + 1;
    let ph = area.bottom.checked_sub(area.top)? + 1;
    let [l, t, r, b] = tpl.grid.bounds.map(|v| v as usize);
    if area.right >= world.width
        || area.bottom >= world.height
        || pw != r - l + 1
        || ph != b - t + 1
        || pw > 400
        || ph > 400
        || !numbered(name)
    {
        return None;
    }
    let table = tpl.objects(bytes).ok()?;
    if table.segment_count != 0 || table.skipped != 0 || !table.markers.is_empty() {
        return None;
    }
    let mut sides = BTreeMap::new();
    for &(i, front, inner) in &basis.outline.expected {
        let cell = (target.left + i % tw, target.top + i / tw);
        if inside(area, cell.0, cell.1) {
            sides.insert(cell, [front, inner]);
        }
    }
    let mut cave = vec![[None; 2]; pw * ph];
    let mut total = 0usize;
    for &(i, front, inner) in &tpl.cells {
        let x = (i % tpl.grid.width) as usize - l;
        let y = (i / tpl.grid.width) as usize - t;
        if x >= pw || y >= ph {
            return None;
        }
        cave[y * pw + x] = [front, inner];
        total += usize::from(front.is_some()) + usize::from(inner.is_some());
    }
    let mut e = Evidence {
        registration: peer,
        file: name.to_owned(),
        template_sha256: digest(bytes),
        portal_key: key.to_owned(),
        area,
        drawing: Vec::new(),
        displaced: 0,
        portal_only: 0,
        retained: 0,
        exterior: 0,
        absent: 0,
        grotto_layers: total,
        can_delete: false,
        ownership_confirmed: false,
        revision: String::new(),
    };
    for y in area.top..=area.bottom {
        let mut line = String::with_capacity(2 * pw);
        for x in area.left..=area.right {
            let here = sides.get(&(x, y)).copied().unwrap_or([None, None]);
            let grotto = cave[(y - area.top) * pw + x - area.left];
            let (f, g) = world.tiles[y * world.width + x];
            let exterior = !inside(target, x, y);
            for (k, id) in [f, g].into_iter().enumerate() {
                let tag = match (here[k], grotto[k]) {
                    (Some(_), None) => {
                        e.portal_only += 1;
                        'p'
                    }
                    (None, None) => '.',
                    (None, Some(_)) if id == u16::MAX && !exterior => {
                        e.absent += 1;
                        'e'
                    }
                    (Some(_), Some(n)) => {
                        // Even one identical side is ambiguous. Never release
                        // the registration on a material collision.
                        if world
                            .materials
                            .get(&id)?
                            .eq_ignore_ascii_case(tpl.names.get(&n)?)
                        {
                            return None;
                        }
                        e.displaced += 1;
                        'd'
                    }
                    (None, Some(n)) => {
                        // Nothing outside the portal area may be missing.
                        // Gaps inside it may be empty, never filled differently.
                        if !world
                            .materials
                            .get(&id)?
                            .eq_ignore_ascii_case(tpl.names.get(&n)?)
                        {
                            return None;
                        }
                        e.retained += 1;
                        e.exterior += usize::from(exterior);
                        'g'
                    }
                };
                line.push(tag);
            }
        }
        e.drawing.push(line);
    }
    // Use the same minimum corroborating layer count as a diagnostic
    // comparison. A bounding box or a handful of visible tiles won't do.
    if e.exterior == 0
        || e.retained < 50
        || e.displaced == 0
        || e.displaced + e.retained + e.absent != total
    {
        return None;
    }
    e.revision = e.fingerprint()?;
    Some(e)
}

pub(crate) fn review<'a>(
    basis: &'a Baseline,
    table: &'a Observation,
    index: usize,
    key: &str,
    levels: &Path,
) -> Option<Separation<'a>> {
    let label = basis.label.split_once(" · 组合 ")?.0;
    let id = match label {
        "portal.map" => "portal",
        "primal_portal.map" => "primal_portal",
        _ => return None,
    };
    let anchors = &basis.outline.objects;
    if !anchors.iter().any(|a| a.id == id)
        || anchors.iter().any(|a| a.id != id && a.id != "prison_door")
        || key.len() != 64
        || !key.bytes().all(|v| v.is_ascii_hexdigit())
    {
        return None;
    }
    let peer = other(&table.rooms, index, basis.outline.area)?;
    let area = table.rooms[peer].area;
    // A cave marker contradicts an object-free cave, regardless of how
    // many nearby terrain layers happen to match.
    if table
        .objects
        .iter()
        .any(|v| super::in_area(v, area) && crate::world_objects::cave_anchor(&v.id))
    {
        return None;
    }
    let catalog = crate::get_structure_catalog();
    let row = only_template(catalog["rows"].as_array()?, area)?;
    let (tpl, bytes) = room_templates::checked_file(levels, row)?;
    let evidence = classify(basis, peer, area, key, row["file"].as_str()?, &tpl, &bytes)?;
    Some(Separation {
        evidence,
        basis,
        rooms: &table.rooms,
        index,
    })
}

impl Separation<'_> {
    pub(crate) fn selection(
        &self,
        revision: &str,
        scope: Scope,
        picked: &[Anchor],
    ) -> Result<LayerSelection> {
        if picked.is_empty() || revision != self.evidence.revision {
            return Err("重叠图层或手选记录已变化，请重新核对".into());
        }
        // The only rectangle that may be excluded here is the independently
        // rechecked, object-free peer. The real registrations stay unchanged.
        let peer = self.evidence.registration;
        let mut blockers = self.rooms.to_vec();
        blockers.remove(peer);
        let index = self.index - usize::from(self.index > peer);
        let mut result = select_picked_layers(self.basis, &blockers, index, scope, picked)?;
        result.registration = self.index;
        let a = self.evidence.area;
        let w = self.basis.world.width;
        for &(pos, front, inner) in &result.cells {
            let (x, y) = (pos % w, pos / w);
            if !inside(a, x, y) {
                continue;
            }
            let (f, g) = self.basis.world.tiles[pos];
            let row = self.evidence.drawing[y - a.top].as_bytes();
            for (side, (before, after)) in [(f, front), (g, inner)].into_iter().enumerate() {
                if before != after && !matches!(row[2 * (x - a.left) + side], b'd' | b'p') {
                    return Err("重叠处有非目标层发生变化".into());
                }
            }
        }
        Ok(result)
    }
}
