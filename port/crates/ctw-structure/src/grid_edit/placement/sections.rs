//! Additional segmented sheets for explicit, material-only placement.
//! The first piece of each group occupies that group's slot on the base
//! image. Alternative pieces are stored separately. Do not use this for
//! detecting generated rooms or inferring the game's weights/repetitions.
use super::{PortalRoom, Result, Template, EMPTY};
use crate::template_objects::{Marker, ObjectTable};
use std::collections::{BTreeMap, BTreeSet};

type Pixel = (usize, usize, (u16, u16));
struct Layout {
    width: usize,
    height: usize,
    cells: Vec<Pixel>,
    // Source part index and destination origin, including empty pixels.
    slots: Vec<(usize, u32, u32)>,
}

struct Sheet {
    parts: &'static [Part],
    base_right: u32,
    layouts: Vec<Layout>,
}

pub(super) struct Choices(Kind);
enum Kind {
    Numbered(PortalRoom),
    Manual(Sheet),
}
impl Choices {
    pub(super) fn read(tpl: &Template, bytes: &[u8]) -> Result<Option<Self>> {
        let table = tpl.objects(bytes)?;
        Self::from_table(tpl, bytes, &table)
    }
    fn from_table(tpl: &Template, bytes: &[u8], table: &ObjectTable) -> Result<Option<Self>> {
        if table.segment_count == 0 {
            return Ok(None);
        }
        if let Some(room) = PortalRoom::from_template(tpl, bytes) {
            return Ok(Some(Self(Kind::Numbered(room))));
        }
        let layout = manual(tpl, bytes, table.segment_start, table.segment_count)
            .ok_or("分段结构与已核对的布局不一致，不能直接放置整张原图")?;
        Ok(Some(Self(Kind::Manual(layout))))
    }
    pub(super) fn len(&self) -> usize {
        match &self.0 {
            Kind::Numbered(room) => room.variant_count(),
            Kind::Manual(v) => v.layouts.len(),
        }
    }
    pub(super) fn get(&self, n: usize) -> Option<(usize, usize, &[Pixel])> {
        match &self.0 {
            Kind::Numbered(room) => room.material_variant(n),
            Kind::Manual(v) => {
                let l = v.layouts.get(n.checked_sub(1)?)?;
                Some((l.width, l.height, &l.cells))
            }
        }
    }
}

// x,y,width,height,group,two flags. The final colour field has no bearing
// on the cutout. Match the complete directory before using any coordinates.
type Part = [u32; 7];
const MEDIUM: &[Part] = &[
    [19, 3, 10, 14, 0, 1, 1],
    [30, 3, 10, 14, 0, 1, 1],
    [41, 3, 10, 14, 0, 1, 1],
];
const OLD: &[Part] = &[
    [3, 3, 4, 8, 0, 1, 1],
    [7, 3, 2, 8, 1, 1, 1],
    [16, 3, 3, 8, 2, 1, 1],
    [22, 3, 2, 8, 1, 1, 2],
    [26, 3, 2, 8, 1, 1, 2],
    [29, 3, 2, 8, 1, 1, 2],
    [32, 3, 4, 8, 0, 1, 1],
    [37, 3, 5, 8, 2, 1, 1],
];
const RUINS: &[Part] = &[
    [28, 19, 12, 18, 0, 1, 1],
    [59, 19, 12, 18, 1, 1, 1],
    [72, 19, 12, 18, 0, 1, 1],
    [85, 19, 12, 18, 1, 1, 1],
];

fn inside(x: u32, y: u32, p: &Part) -> bool {
    (p[0]..p[0] + p[2]).contains(&x) && (p[1]..p[1] + p[3]).contains(&y)
}

fn manual(tpl: &Template, bytes: &[u8], start: usize, count: usize) -> Option<Sheet> {
    let grid = &tpl.grid;
    let [left, top, _, bottom] = grid.bounds;
    let (parts, base_right) = match (grid.version, grid.width, grid.height, grid.bounds) {
        (626, 54, 25, [3, 3, 50, 21]) => (MEDIUM, 28),
        (616, 45, 14, [3, 3, 41, 10]) => (OLD, 18),
        (616, 100, 50, [28, 19, 96, 37]) => (RUINS, 70),
        _ => return None,
    };
    if count != parts.len() {
        return None;
    }
    let mut groups = BTreeMap::<u32, Vec<usize>>::new();
    for (i, p) in parts.iter().enumerate() {
        let offset = start + 4 + i * 32;
        let actual = bytes.get(offset..offset + 28)?;
        if !actual
            .iter()
            .copied()
            .eq(p.iter().flat_map(|n| n.to_le_bytes()))
        {
            return None;
        }
        groups.entry(p[4]).or_default().push(i);
    }
    let mut fixed = Vec::new();
    let mut pieces = vec![Vec::new(); count];
    for &(idx, a, b) in &tpl.cells {
        let (x, y) = (idx % grid.width, idx / grid.width);
        let pixel = (a.unwrap_or(EMPTY), b.unwrap_or(EMPTY));
        if let Some(i) = parts.iter().position(|p| inside(x, y, p)) {
            pieces[i].push((x - parts[i][0], y - parts[i][1], pixel));
        } else {
            // In the medium sheet, y=17 under the first slot belongs to
            // the fixed base, even when columns 19..=28 are substituted.
            if x < left || x > base_right || y < top || y > bottom {
                return None;
            }
            fixed.push(((x - left) as usize, (y - top) as usize, pixel));
        }
    }
    if fixed.is_empty() || pieces.iter().any(Vec::is_empty) {
        return None;
    }
    // The last group varies fastest. Select exactly one piece per group.
    let mut layouts = vec![(fixed, Vec::new())];
    for group in groups.values() {
        let [x, y, w, h, ..] = parts[group[0]];
        let mut next = Vec::new();
        for (existing, selected) in layouts {
            for &i in group {
                let part = parts[i];
                if part[3] != h || (part[2] != w && x + w != base_right + 1) {
                    return None;
                }
                let mut cells = existing.clone();
                for &(dx, dy, tile) in &pieces[i] {
                    cells.push(((x - left + dx) as usize, (y - top + dy) as usize, tile));
                }
                let mut slots = selected.clone();
                slots.push((i, x - left, y - top));
                next.push((cells, slots));
            }
        }
        layouts = next;
    }
    let layouts = layouts
        .into_iter()
        .map(|(cells, slots)| {
            let mut occupied = BTreeSet::new();
            if !cells.iter().all(|&(x, y, _)| occupied.insert((x, y))) {
                return None;
            }
            let width = cells.iter().map(|c| c.0).max()? + 1;
            let height = cells.iter().map(|c| c.1).max()? + 1;
            Some(Layout {
                width,
                height,
                cells,
                slots,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Sheet {
        parts,
        base_right,
        layouts,
    })
}

/// Reference points for drawing a placement preview only. Never pass a
/// partial set into room matching, selection, or ownership checks.
#[derive(Debug)]
pub struct ReferenceMarkers {
    pub markers: Vec<Marker>,
    pub skipped: SkippedMarkers,
    pub issues: Vec<MarkerIssue>,
}

/// Diagnostic only. A duplicate may have a position in the selected layout,
/// but none of these records may enter a placement or matching mask.
#[derive(Debug, serde::Serialize)]
pub struct MarkerIssue {
    pub record: usize,
    pub id: String,
    pub reason: &'static str,
    pub pixels: [Option<f32>; 2],
    pub relative: Option<[usize; 2]>,
}

impl MarkerIssue {
    fn from_marker(record: usize, marker: &Marker) -> Self {
        Self {
            record,
            id: marker.id.clone(),
            reason: "outside",
            pixels: [marker.col, marker.row].map(|n| Some((n * 60 + 30) as f32)),
            relative: None,
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct SkippedMarkers {
    pub invalid: usize,
    pub outside: usize,
    pub duplicate: usize,
    pub unselected: usize,
}

/// Keep the same destination origins as the material layout. An object may
/// be on an empty pixel. An alternative slot is not part of the fixed base,
/// even when it is the first slot printed on the source sheet.
pub fn reference_markers(
    tpl: &Template,
    bytes: &[u8],
    number: Option<usize>,
    width: usize,
    height: usize,
) -> Option<ReferenceMarkers> {
    let table = tpl.objects(bytes).ok()?;
    let choices = Choices::from_table(tpl, bytes, &table).ok()?;
    let [left, top, right, bottom] = tpl.grid.bounds;
    let mut skipped = SkippedMarkers {
        invalid: table.skipped,
        ..Default::default()
    };
    let mut issues: Vec<_> = table
        .rejected
        .iter()
        .map(|r| MarkerIssue {
            record: r.record,
            id: r.id.clone(),
            reason: "invalid",
            relative: None,
            pixels: r.pixel_bits.map(|bits| {
                let v = f32::from_bits(bits);
                v.is_finite().then_some(v)
            }),
        })
        .collect();
    let (base_right, parts, slots) = match (&choices, number) {
        (None, None) => {
            if width != right.checked_sub(left)? as usize + 1
                || height != bottom.checked_sub(top)? as usize + 1
            {
                return None;
            }
            (right, &[][..], &[][..])
        }
        (Some(Choices(Kind::Numbered(room))), Some(n)) => {
            let markers = room.variant_markers(n, width, height)?;
            skipped.unselected = table.markers.len().checked_sub(markers.len())?;
            return Some(ReferenceMarkers {
                markers,
                skipped,
                issues,
            });
        }
        (Some(Choices(Kind::Manual(sheet))), Some(n)) => {
            let layout = sheet.layouts.get(n.checked_sub(1)?)?;
            if (width, height) != (layout.width, layout.height) {
                return None;
            }
            (sheet.base_right, sheet.parts, layout.slots.as_slice())
        }
        _ => return None,
    };
    let mut projected = Vec::new();
    let mut occurrences = BTreeMap::new();
    let mut record = 0;
    let mut rejected = table.rejected.iter().peekable();
    for mut marker in table.markers {
        record += 1;
        while rejected.peek().is_some_and(|r| r.record == record) {
            rejected.next();
            record += 1;
        }
        let point = MarkerIssue::from_marker(record, &marker);
        let (x, y) = (marker.col as u32, marker.row as u32);
        let (col, row) = if let Some(i) = parts.iter().position(|p| inside(x, y, p)) {
            let Some(&(_, sx, sy)) = slots.iter().find(|s| s.0 == i) else {
                skipped.unselected += 1;
                continue;
            };
            (sx + (x - parts[i][0]), sy + (y - parts[i][1]))
        } else if (left..=base_right).contains(&x) && (top..=bottom).contains(&y) {
            (x - left, y - top)
        } else {
            skipped.outside += 1;
            issues.push(point);
            continue;
        };
        marker.col = col as usize;
        marker.row = row as usize;
        if marker.col >= width || marker.row >= height {
            skipped.outside += 1;
            issues.push(point);
            continue;
        }
        *occurrences.entry(marker.clone()).or_insert(0usize) += 1;
        projected.push((marker, point));
    }
    // Do not pick an arbitrary winner among identical records.
    let mut markers = Vec::new();
    for (marker, mut issue) in projected {
        if occurrences[&marker] > 1 {
            skipped.duplicate += 1;
            issue.reason = "duplicate";
            issue.relative = Some([marker.col, marker.row]);
            issues.push(issue);
        } else {
            markers.push(marker);
        }
    }
    issues.sort_unstable_by_key(|p| p.record);
    Some(ReferenceMarkers {
        markers,
        skipped,
        issues,
    })
}
