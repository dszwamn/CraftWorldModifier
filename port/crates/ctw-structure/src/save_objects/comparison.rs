//! Per-file serials explain differences between two observations. Matching
//! a serial across files never establishes continuity or room ownership.
use super::{Object, Observation, Result};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// A second independent observation, not proof of continuity. "Unseen"
/// requires a complete earlier set of non-sentinel markers, even outside
/// the registration. A relocated or duplicated marker vetoes auto-selection.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MarkerMatch {
    Same,
    Renumbered,
    Elsewhere,
    Changed,
    Unseen,
    Ambiguous,
    Unknown,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct AnchorTrace {
    pub marker: MarkerMatch,
    pub current: Object,
    /// All prior records of this type at this cell, even if numbered differently.
    pub previous: Vec<u32>,
    /// Another location or type previously used this file-local number.
    pub previous_use: Option<Object>,
    pub other_before: usize,
    pub other_after: usize,
    /// A simultaneous decrease at a different cell can also indicate movement.
    pub missing_elsewhere: usize,
}

struct Index<'a> {
    by_serial: BTreeMap<u32, &'a Object>,
    by_marker: BTreeMap<u64, Option<&'a Object>>,
    missing_marker: bool,
    // Signed coordinates also distinguish a camp at row -1 from row 0.
    by_anchor: BTreeMap<(&'a str, i32, i32), Vec<u32>>,
    by_cell: BTreeMap<(i32, i32), usize>,
}
fn index(table: &Observation, local: Option<(usize, usize)>) -> Result<Index<'_>> {
    let mut out = Index {
        by_serial: BTreeMap::new(),
        by_marker: BTreeMap::new(),
        missing_marker: false,
        by_anchor: BTreeMap::new(),
        by_cell: BTreeMap::new(),
    };
    for o in &table.objects {
        if o.serial == 0 || o.serial == u32::MAX || out.by_serial.insert(o.serial, o).is_some() {
            return Err("同一存档内对象序号无效或重复");
        }
        if matches!(o.marker, 0 | u64::MAX) {
            out.missing_marker = true;
        } else {
            out.by_marker
                .entry(o.marker)
                .and_modify(|v| *v = None)
                .or_insert(Some(o));
        }
        if let Some((w, h)) = local {
            o.validate_position(w, h)?;
        } else if !o.on_map {
            return Err("图外对象无法参与全图锚点对照");
        }
        if o.moving() {
            continue;
        }
        *out.by_cell.entry((o.col, o.row)).or_default() += 1;
        out.by_anchor
            .entry((&o.id, o.col, o.row))
            .or_default()
            .push(o.serial);
    }
    for group in out.by_anchor.values_mut() {
        group.sort_unstable();
    }
    Ok(out)
}

/// Return every selected anchor in file order, requiring an unambiguous
/// record in the later table. Prior duplicates remain visible and distinct.
pub fn trace_anchors(
    before: &Observation,
    after: &Observation,
    serials: &[u32],
) -> Result<Vec<AnchorTrace>> {
    trace(before, after, serials, None)
}

/// Local review retains all serials and changes of position including known
/// off-map records. Only a unique, fixed in-grid record can be selected.
/// This result cannot be used for whole-world or generation comparisons.
pub fn trace_room_anchors(
    before: &Observation,
    after: &Observation,
    serials: &[u32],
    width: usize,
    height: usize,
) -> Result<Vec<AnchorTrace>> {
    trace(before, after, serials, Some((width, height)))
}

fn trace(
    before: &Observation,
    after: &Observation,
    serials: &[u32],
    local: Option<(usize, usize)>,
) -> Result<Vec<AnchorTrace>> {
    let mut wanted: BTreeSet<_> = serials.iter().copied().collect();
    if wanted.is_empty() || wanted.len() != serials.len() || wanted.len() > after.objects.len() {
        return Err("匹配对象列表为空、重复或超出当前存档");
    }
    let old = index(before, local)?;
    let now = index(after, local)?;
    let mut losses = BTreeMap::<&str, usize>::new();
    for (a, group) in &old.by_anchor {
        let n = now.by_anchor.get(a).map_or(0, Vec::len);
        *losses.entry(a.0).or_default() += group.len().saturating_sub(n);
    }
    let mut traces = Vec::with_capacity(wanted.len());
    for current in &after.objects {
        if !wanted.remove(&current.serial) {
            continue;
        }
        if !current.on_map || current.moving() {
            return Err("所选记录不是固定锚点");
        }
        let a = (current.id.as_str(), current.col, current.row);
        if now.by_anchor[&a].len() != 1 {
            return Err("当前存档的同名同格记录不唯一");
        }
        let previous = old.by_anchor.get(&a).cloned().unwrap_or_default();
        let previous_use = old
            .by_serial
            .get(&current.serial)
            .filter(|o| o.id != current.id || o.col != current.col || o.row != current.row)
            .map(|o| (*o).clone());
        let cell = (current.col, current.row);
        let marker = match (
            now.by_marker.get(&current.marker),
            old.by_marker.get(&current.marker),
        ) {
            (None, _) => MarkerMatch::Unknown,
            (Some(None), _) | (_, Some(None)) => MarkerMatch::Ambiguous,
            (_, Some(Some(o))) if (o.id.as_str(), o.col, o.row) != a => MarkerMatch::Elsewhere,
            (_, Some(Some(o))) if o.serial == current.serial => MarkerMatch::Same,
            (_, Some(Some(_))) => MarkerMatch::Renumbered,
            (_, None) if old.missing_marker => MarkerMatch::Unknown,
            (_, None) if previous.is_empty() => MarkerMatch::Unseen,
            (_, None) => MarkerMatch::Changed,
        };
        traces.push(AnchorTrace {
            marker,
            current: current.clone(),
            other_before: old.by_cell.get(&cell).copied().unwrap_or(0) - previous.len(),
            other_after: now.by_cell[&cell] - 1,
            missing_elsewhere: losses.get(a.0).copied().unwrap_or(0)
                - previous.len().saturating_sub(1),
            previous,
            previous_use,
        });
    }
    if !wanted.is_empty() {
        return Err("所选锚点序号已不在当前存档");
    }
    Ok(traces)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn obj(serial: u32, id: &str, col: i32) -> Object {
        Object {
            id: id.into(),
            marker: serial.into(),
            col,
            row: 2,
            on_map: true,
            serial,
        }
    }
    fn table(objects: Vec<Object>) -> Observation {
        Observation {
            objects,
            rooms: vec![],
        }
    }

    #[test]
    fn distinguish_same_serial_replacement_relocation_and_reused_markers() {
        use MarkerMatch::*;
        let one = obj(5, "gate", 2);
        let changed = |s, c, m| Object {
            serial: s,
            col: c,
            marker: m,
            ..one.clone()
        };
        let trace = |a, b| trace_anchors(&table(a), &table(b), &[5]).unwrap()[0].marker;
        for (old, want) in [
            (vec![], Unseen),
            (vec![one.clone()], Same),
            (vec![changed(5, 2, 77)], Changed),
            (vec![changed(8, 2, 5)], Renumbered),
            (vec![changed(8, 4, 5)], Elsewhere),
            (vec![changed(8, 4, 0)], Unknown),
            (vec![changed(8, 4, 5), one.clone()], Ambiguous),
        ] {
            assert_eq!(trace(old, vec![one.clone()]), want);
        }
        assert_eq!(
            trace(vec![], vec![one.clone(), changed(9, 1, 5)]),
            Ambiguous
        );
        assert_eq!(trace(vec![], vec![changed(5, 2, u64::MAX)]), Unknown);
        assert_eq!(trace(vec![], vec![changed(5, 2, 0)]), Unknown);
    }

    #[test]
    fn keep_prior_duplicates_reuse_moves_and_other_occupants_separate() {
        let before = table(vec![
            obj(90, "gate", 2),
            obj(2, "gate", 2),
            obj(3, "gate", 4),
            obj(4, "gate", 8),
            obj(5, "fern", 6),
            obj(6, "dwarf_ghost", 6),
            obj(7, "torch", 7),
            obj(8, "gate", 7),
        ]);
        let after = table(vec![
            obj(10, "gate", 2),
            obj(4, "gate", 5),
            obj(5, "gate", 6),
            obj(11, "torch", 6),
            obj(12, "torch", 6),
            obj(9, "gate", 7),
            obj(6, "dwarf_ghost", 8),
            obj(13, "new", 8),
        ]);
        let rows = trace_anchors(&before, &after, &[13, 9, 5, 4, 10]).unwrap();
        assert_eq!(rows[0].previous, [2, 90]);
        assert_eq!(rows[0].missing_elsewhere, 2);
        assert_eq!(rows[1].previous_use, Some(obj(4, "gate", 8)));
        assert_eq!(rows[1].missing_elsewhere, 3);
        assert_eq!(rows[2].previous_use, Some(obj(5, "fern", 6)));
        assert_eq!((rows[2].other_before, rows[2].other_after), (1, 2));
        assert_eq!(rows[3].previous, [8]);
        assert_eq!(rows[3].other_before, 1);
        assert_eq!(rows[4].previous, Vec::<u32>::new());
        assert_eq!((rows[4].other_before, rows[4].other_after), (1, 0));
        assert_eq!(rows[4].missing_elsewhere, 0);
        assert!(rows[4].previous_use.is_none());
        for invalid in [vec![], vec![4, 4], vec![11], vec![12], vec![6], vec![99]] {
            assert!(trace_anchors(&before, &after, &invalid).is_err());
        }
    }
    #[test]
    fn a_local_trace_preserves_negative_rows_and_all_serials_without_selecting_them() {
        let outside = Object {
            row: -1,
            on_map: false,
            ..obj(7, "frostling_camp", 2)
        };
        let at_border = Object {
            row: 0,
            on_map: true,
            ..outside.clone()
        };
        let before = table(vec![outside.clone(), obj(8, "tree", 2)]);
        let after = table(vec![at_border.clone(), obj(8, "tree", 2)]);
        assert!(trace_anchors(&before, &after, &[7]).is_err());
        assert!(trace_anchors(&after, &before, &[8]).is_err());
        let rows = trace_room_anchors(&before, &after, &[7], 5, 3).unwrap();
        assert!(rows[0].previous.is_empty());
        assert_eq!(rows[0].previous_use, Some(outside.clone()));
        assert_eq!(rows[0].missing_elsewhere, 1);
        assert_eq!(rows[0].other_before, 0);
        assert!(trace_room_anchors(&after, &before, &[7], 5, 3).is_err());
        for invalid in [
            Object {
                id: "gate".into(),
                ..outside.clone()
            },
            Object {
                row: -2,
                ..outside.clone()
            },
            Object {
                col: 5,
                ..outside.clone()
            },
            Object {
                col: -1,
                ..outside.clone()
            },
            Object {
                on_map: true,
                ..outside.clone()
            },
            Object {
                on_map: false,
                ..at_border
            },
            Object {
                serial: 8,
                ..outside
            },
        ] {
            let malformed = table(vec![invalid, obj(8, "tree", 2)]);
            assert!(trace_room_anchors(&malformed, &after, &[7], 5, 3).is_err());
        }
    }
    #[test]
    fn reject_ambiguous_files_and_preserve_file_order() {
        let base = table(vec![obj(1, "a", 1), obj(3, "a", 3)]);
        let mut malformed = base.clone();
        malformed.objects[1].serial = 1;
        assert!(trace_anchors(&malformed, &base, &[1]).is_err());
        assert!(trace_anchors(&base, &malformed, &[1]).is_err());
        let mut off = base.clone();
        off.objects[1].on_map = false;
        assert!(trace_anchors(&off, &base, &[1]).is_err());
        let unchanged = trace_anchors(&base, &base, &[3, 1]).unwrap();
        assert_eq!(unchanged[0].previous, [1]);
        assert_eq!(unchanged[1].previous, [3]);
        assert!(unchanged
            .iter()
            .all(|r| r.previous_use.is_none() && r.missing_elsewhere == 0));
    }
}
