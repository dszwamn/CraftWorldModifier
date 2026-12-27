//! Exact selection of independent object anchors. This is an offline model:
//! no rectangular expansion, inferred footprints or world writes. Session
//! serials are input evidence only and never become part of a Projection.
pub mod archive;
pub mod catalog;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub id: String,
    pub col: usize,
    pub row: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Action {
    #[serde(deserialize_with = "deserialize_remove")]
    Remove,
    Copy {
        left: usize,
        top: usize,
    },
}

// Internally tagged unit variants otherwise discard extra fields.
fn deserialize_remove<'de, D: serde::Deserializer<'de>>(input: D) -> Result<(), D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}
    Empty::deserialize(input).map(|_| ())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, remote = "Self")]
pub struct CopyPoint {
    pub source_serial: u32,
    pub col: usize,
    pub row: usize,
}

// Serde also accepts a positional array for a named struct by default.
impl<'de> Deserialize<'de> for CopyPoint {
    fn deserialize<D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct NamedPoint;
        impl<'de> serde::de::Visitor<'de> for NamedPoint {
            type Value = CopyPoint;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("包含 source_serial、col、row 的复制落点对象")
            }
            fn visit_map<M: serde::de::MapAccess<'de>>(
                self,
                map: M,
            ) -> Result<CopyPoint, M::Error> {
                CopyPoint::deserialize(serde::de::value::MapAccessDeserializer::new(map))
            }
        }
        input.deserialize_map(NamedPoint)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projection {
    pub area: Area,
    pub action: Action,
    pub source: Vec<Anchor>,
    pub copies: Vec<Anchor>,
    pub expected: Vec<Anchor>,
    pub unselected_inside: usize,
    pub unselected_outside: usize,
    pub shared_cells: Vec<Anchor>,
}

fn counts(rows: &[Anchor]) -> BTreeMap<&Anchor, usize> {
    let mut counts = BTreeMap::new();
    for row in rows {
        *counts.entry(row).or_default() += 1;
    }
    counts
}

pub fn project(
    width: usize,
    height: usize,
    all: &[Anchor],
    area: Area,
    selected: &[usize],
    action: Action,
) -> Result<Projection, &'static str> {
    project_checked(
        (width, height),
        all,
        area,
        selected,
        action,
        Identity::Anchors,
        None,
    )
}

enum Identity<'a> {
    Anchors,
    Records,
    Registered { unverified: BTreeSet<&'a Anchor> },
}

fn supported(a: &Anchor, action: Action) -> bool {
    catalog::rule(&a.id).is_some_and(|rule| match action {
        Action::Copy { .. } => !rule.single_only,
        Action::Remove => !rule.protected,
    })
}

/// Only a verified current-build scan may supply serials, in full anchor order.
/// Explicit destinations, in contrast, follow the user's selection order.
pub fn project_session(
    dimensions: (usize, usize),
    all: &[Anchor],
    area: Area,
    selected: &[usize],
    action: Action,
    current_serials: Option<&[Option<u32>]>,
    copy_points: Option<&[CopyPoint]>,
) -> Result<Projection, &'static str> {
    let Some(serials) = current_serials else {
        if copy_points.is_some() {
            return Err("逐一指定落点仅支持 27594712 版的已登记对象");
        }
        return project(dimensions.0, dimensions.1, all, area, selected, action);
    };
    if all.len() > 20000 || serials.len() != all.len() {
        return Err("对象登记列表过长或与锚点数量不符");
    }
    // A missing serial on even one identical peer makes the whole group ambiguous.
    let mut unverified = BTreeSet::new();
    let mut seen = BTreeSet::new();
    for (a, &serial) in all.iter().zip(serials) {
        if let Some(n) = serial {
            if n == 0 || n == u32::MAX || !seen.insert(n) {
                return Err("对象登记编号无效或重复，请重新读取");
            }
        } else {
            unverified.insert(a);
        }
    }
    if let Some(points) = copy_points {
        let Action::Copy { left, top } = action else {
            return Err("删除操作不能指定复制落点");
        };
        if !(1..=32).contains(&points.len()) || points.len() != selected.len() {
            return Err("请为 1 至 32 个所选对象逐一指定复制落点");
        }
        if (points[0].col, points[0].row) != (left, top) {
            return Err("首个复制落点与操作坐标不符");
        }
        for (&idx, point) in selected.iter().zip(points) {
            if !all.get(idx).is_some_and(|a| supported(a, action))
                || serials[idx] != Some(point.source_serial)
            {
                return Err("复制来源须为可独立复制且按选择顺序核对编号的对象");
            }
        }
    }
    project_checked(
        dimensions,
        all,
        area,
        selected,
        action,
        Identity::Registered { unverified },
        copy_points,
    )
}

/// Only for a fixed-record table in its original file order. An identical
/// anchor can occur more than once. Do not use these ordinals across files.
pub fn project_records(
    width: usize,
    height: usize,
    records: &[Anchor],
    selected: &[usize],
    action: Action,
) -> Result<Projection, &'static str> {
    if !(1..=512).contains(&selected.len())
        || selected.last().is_none_or(|i| *i >= records.len())
        || selected.windows(2).any(|p| p[0] >= p[1])
    {
        return Err("勾选记录必须按原表顺序排列且不可重复");
    }
    let first = &records[selected[0]];
    let mut area = Area {
        left: first.col,
        top: first.row,
        right: first.col,
        bottom: first.row,
    };
    for &i in &selected[1..] {
        let o = &records[i];
        area.left = area.left.min(o.col);
        area.right = area.right.max(o.col);
        area.top = area.top.min(o.row);
        area.bottom = area.bottom.max(o.row);
    }
    project_checked(
        (width, height),
        records,
        area,
        selected,
        action,
        Identity::Records,
        None,
    )
}

fn project_checked(
    (width, height): (usize, usize),
    all: &[Anchor],
    area: Area,
    selected: &[usize],
    action: Action,
    identity: Identity<'_>,
    copy_points: Option<&[CopyPoint]>,
) -> Result<Projection, &'static str> {
    if !(1..=1000).contains(&width)
        || !(1..=1000).contains(&height)
        || width * height > 200000
        || area.left > area.right
        || area.top > area.bottom
        || area.right >= width
        || area.bottom >= height
    {
        return Err("选区越界或地图尺寸无效");
    }
    if all.len() > 20000
        || all.iter().any(|a| {
            a.col >= width || a.row >= height || a.id.trim().is_empty() || a.id.len() > 128
        })
    {
        return Err("对象列表不完整或锚点越界");
    }
    let marked = selected.iter().copied().collect::<BTreeSet<_>>();
    if !(1..=512).contains(&marked.len())
        || marked.len() != selected.len()
        || marked.last().is_none_or(|i| *i >= all.len())
    {
        return Err("请选择 1 至 512 个不重复的独立对象");
    }
    let inside = |a: &Anchor| {
        (area.left..=area.right).contains(&a.col) && (area.top..=area.bottom).contains(&a.row)
    };
    let freq = counts(all);
    let mut source = Vec::new();
    let mut from = BTreeSet::new();
    for &idx in selected {
        let a = &all[idx];
        if !inside(a) {
            return Err("目标锚点已不在所选范围内");
        }
        let distinguishable = match &identity {
            Identity::Anchors => false,
            Identity::Records => true,
            Identity::Registered { unverified } => supported(a, action) && !unverified.contains(a),
        };
        if freq[a] != 1 && !distinguishable {
            return Err("同格有多个同类对象，不能唯一复核");
        }
        source.push(a.clone());
        from.insert((a.col, a.row));
    }
    let mut copies = Vec::new();
    if let Action::Copy { left, top } = action {
        let x0 = source.iter().map(|a| a.col).min().unwrap();
        let y0 = source.iter().map(|a| a.row).min().unwrap();
        let mut occupied = all.iter().map(|a| (a.col, a.row)).collect::<BTreeSet<_>>();
        for (i, a) in source.iter().enumerate() {
            let (col, row) = match copy_points {
                Some(destinations) => (destinations[i].col, destinations[i].row),
                None => (
                    left.checked_add(a.col - x0).ok_or("复制目标超出地图宽度")?,
                    top.checked_add(a.row - y0).ok_or("复制目标超出地图高度")?,
                ),
            };
            if col >= width {
                return Err("复制目标超出地图宽度");
            }
            if row >= height {
                return Err("复制目标超出地图高度");
            }
            if !occupied.insert((col, row)) {
                return Err("复制落点与已有锚点或另一目标重叠");
            }
            copies.push(Anchor {
                id: a.id.clone(),
                col,
                row,
            });
        }
    }
    let mut expected = Vec::new();
    let mut unselected_inside = 0;
    let mut shared_cells = Vec::new();
    for (i, a) in all.iter().enumerate() {
        if marked.contains(&i) {
            if action == Action::Remove {
                continue;
            }
        } else if inside(a) {
            unselected_inside += 1;
            if from.contains(&(a.col, a.row)) {
                shared_cells.push(a.clone());
            }
        }
        expected.push(a.clone());
    }
    let unselected_outside = all.len() - unselected_inside - marked.len();
    expected.extend(copies.iter().cloned());
    Ok(Projection {
        area,
        action,
        source,
        copies,
        expected,
        unselected_inside,
        unselected_outside,
        shared_cells,
    })
}

/// Multiset differences retain an extra or missing duplicate at the same coordinate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Comparison {
    pub matched: usize,
    pub missing: Vec<Anchor>,
    pub unexpected: Vec<Anchor>,
}
pub fn compare(expected: &[Anchor], observed: &[Anchor]) -> Comparison {
    let mut rest = counts(observed);
    let mut missing = Vec::new();
    for a in expected {
        match rest.get_mut(a) {
            Some(n) if *n > 0 => *n -= 1,
            _ => missing.push(a.clone()),
        }
    }
    let unexpected = rest
        .into_iter()
        .flat_map(|(a, n)| std::iter::repeat_n(a.clone(), n))
        .collect();
    Comparison {
        matched: expected.len() - missing.len(),
        missing,
        unexpected,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn a(id: &str, col: usize, row: usize) -> Anchor {
        Anchor {
            id: id.into(),
            col,
            row,
        }
    }
    const AREA: Area = Area {
        left: 3,
        top: 6,
        right: 6,
        bottom: 9,
    };

    #[test]
    fn picking_one_does_not_remove_an_anchor_in_the_same_cell() {
        let all = vec![
            a("egg", 4, 7),
            a("tree", 4, 7),
            a("egg", 3, 6),
            a("egg", 7, 7),
        ];
        let p = project(12, 11, &all, AREA, &[0], Action::Remove).unwrap();
        assert_eq!(p.expected, all[1..]);
        assert_eq!(p.shared_cells, [all[1].clone()]);
        assert_eq!((p.unselected_inside, p.unselected_outside), (2, 1));
        assert!(project(12, 11, &all, AREA, &[0, 3], Action::Remove).is_err());
        for ids in [&[][..], &[0, 0], &[4], &[3]] {
            assert!(project(12, 11, &all, AREA, ids, Action::Remove).is_err());
        }
        let duplicates = [a("egg", 4, 7), a("egg", 4, 7)];
        assert!(project(12, 11, &duplicates, AREA, &[1], Action::Remove).is_err());
        let diff = compare(&duplicates, &duplicates[..1]);
        assert_eq!(diff.missing, duplicates[1..]);
        assert_eq!(diff.matched, 1);
        assert_eq!(
            compare(&duplicates[..1], &duplicates).unexpected,
            duplicates[1..]
        );
    }

    #[test]
    fn copy_preserves_offsets_and_rejects_every_kind_of_collision() {
        let all = vec![
            a("egg", 4, 7),
            a("tree", 4, 7),
            a("rock", 6, 9),
            a("egg", 7, 7),
        ];
        let copy =
            |left, top, ids: &[usize]| project(12, 11, &all, AREA, ids, Action::Copy { left, top });
        let p = copy(9, 8, &[2, 0]).unwrap();
        assert_eq!(p.copies, [a("rock", 11, 10), a("egg", 9, 8)]);
        assert_eq!(p.expected[..4], all);
        assert!(copy(9, 8, &[0, 1]).is_err());
        assert!(copy(5, 5, &[2, 0]).is_err());
        assert!(copy(10, 8, &[0, 2]).is_err());
        assert!(copy(9, 9, &[2, 0]).is_err());
        assert!(copy(usize::MAX, 1, &[2]).is_err());
    }

    fn point(source_serial: u32, col: usize, row: usize) -> CopyPoint {
        CopyPoint {
            source_serial,
            col,
            row,
        }
    }

    #[test]
    fn explicit_points_use_selection_order_and_the_first_destination() {
        let all = [
            a("dragon_egg", 4, 7),
            a("scroll_chest", 6, 9),
            a("tree", 4, 7),
            a("rock", 10, 1),
        ];
        let serials = [Some(71), Some(93), None, None];
        let action = Action::Copy { left: 9, top: 8 };
        let points = [point(93, 9, 8), point(71, 1, 0)];
        let copy = |destinations: Option<&[CopyPoint]>| {
            project_session(
                (12, 11),
                &all,
                AREA,
                &[1, 0],
                action,
                Some(&serials),
                destinations,
            )
        };
        let p = copy(Some(&points)).unwrap();
        assert_eq!(p.action, action);
        assert_eq!(p.source, [all[1].clone(), all[0].clone()]);
        assert_eq!(p.copies, [a("scroll_chest", 9, 8), a("dragon_egg", 1, 0)]);
        assert_eq!(p.expected[..all.len()], all);
        assert_eq!(p.expected[all.len()..], p.copies);
        assert_eq!(p.shared_cells, all[2..3]);
        assert_eq!((p.unselected_inside, p.unselected_outside), (1, 1));
        assert_eq!(
            copy(None).unwrap(),
            project(12, 11, &all, AREA, &[1, 0], action).unwrap()
        );
        assert_ne!(
            archive::rebuild(12, 11, &all, AREA, &p.source, action).unwrap(),
            p
        );
        assert!(copy(Some(&[])).is_err());
        assert!(copy(Some(&points[..1])).is_err());
        for invalid in [
            [point(71, 9, 8), point(93, 1, 0)],
            [points[0], point(93, 1, 0)],
            [point(93, 8, 8), points[1]],
            [point(93, 9, 7), points[1]],
            [points[0], point(71, 12, 0)],
            [points[0], point(71, 0, usize::MAX)],
            [points[0], point(71, 4, 7)],
            [points[0], point(71, 10, 1)],
            [points[0], point(71, 9, 8)],
        ] {
            assert!(copy(Some(&invalid)).is_err(), "{invalid:?}");
        }
    }

    #[test]
    fn explicit_points_require_current_verified_sources_and_a_copy_action() {
        let all = [
            a("dragon_egg", 4, 7),
            a("scroll_chest", 7, 7),
            a("tree", 5, 8),
        ];
        let serials = [Some(71), Some(72), Some(73)];
        let action = Action::Copy { left: 3, top: 2 };
        let attempt = |selected: &[usize], action, ids: Option<&[Option<u32>]>, serial| {
            let points = vec![point(serial, 3, 2); selected.len()];
            project_session((12, 11), &all, AREA, selected, action, ids, Some(&points))
        };
        assert!(attempt(&[0], action, Some(&serials), 71).is_ok());
        assert!(attempt(&[0], Action::Remove, Some(&serials), 71).is_err());
        assert!(attempt(&[0], action, None, 71).is_err());
        assert!(attempt(&[0], action, Some(&serials[..1]), 71).is_err());
        assert!(attempt(&[0], action, Some(&serials), 72).is_err());
        assert!(attempt(&[1], action, Some(&serials), 72).is_err());
        assert!(attempt(&[2], action, Some(&serials), 73).is_err());
        for selection in [&[][..], &[0, 0], &[3]] {
            assert!(attempt(selection, action, Some(&serials), 71).is_err());
        }
        for bad in [None, Some(0), Some(u32::MAX), Some(73)] {
            let ids = [bad, Some(72), Some(73)];
            assert!(attempt(&[0], action, Some(&ids), bad.unwrap_or(71)).is_err());
        }
    }

    #[test]
    fn explicit_limit_does_not_truncate_or_change_group_translation() {
        let all = (0..33).map(|x| a("dragon_egg", x, 0)).collect::<Vec<_>>();
        let ids = (1..=33).map(Some).collect::<Vec<_>>();
        let selected = (0..33).collect::<Vec<_>>();
        let points = (0..33)
            .map(|x| point(x as u32 + 1, x, 1))
            .collect::<Vec<_>>();
        let area = Area {
            left: 0,
            top: 0,
            right: 32,
            bottom: 0,
        };
        let action = Action::Copy { left: 0, top: 1 };
        let copy = |n, destinations: Option<&[CopyPoint]>| {
            project_session(
                (33, 2),
                &all,
                area,
                &selected[..n],
                action,
                Some(&ids),
                destinations,
            )
        };
        assert_eq!(copy(32, Some(&points[..32])).unwrap().copies.len(), 32);
        assert!(copy(33, Some(&points)).is_err());
        assert_eq!(copy(33, None).unwrap().copies.len(), 33);
    }

    #[test]
    fn coincident_objects_need_distinct_registration_for_every_peer() {
        let all = [a("dragon_egg", 4, 7), a("dragon_egg", 4, 7)];
        let ids = [Some(71), Some(72)];
        let remove = |serials: Option<&[Option<u32>]>| {
            project_session((12, 11), &all, AREA, &[1], Action::Remove, serials, None)
        };
        let p = remove(Some(&ids)).unwrap();
        assert_eq!(p.expected, all[..1]);
        assert_eq!(p.shared_cells, all[..1]);
        assert!(remove(None).is_err());
        assert!(remove(Some(&[None, Some(72)])).is_err());
        assert!(remove(Some(&[Some(71), None])).is_err());
        assert!(remove(Some(&[Some(72), Some(72)])).is_err());
        assert!(archive::rebuild(12, 11, &all, AREA, &p.source, p.action).is_err());
        let action = Action::Copy { left: 8, top: 2 };
        let points = [point(72, 8, 2), point(71, 0, 3)];
        let copy = |destinations: Option<&[CopyPoint]>| {
            project_session(
                (12, 11),
                &all,
                AREA,
                &[1, 0],
                action,
                Some(&ids),
                destinations,
            )
        };
        assert!(copy(None).is_err());
        assert_eq!(
            copy(Some(&points)).unwrap().copies,
            [a("dragon_egg", 8, 2), a("dragon_egg", 0, 3)]
        );
    }

    #[test]
    fn copy_protocol_rejects_unknown_fields_and_invalid_shapes() {
        use serde_json::{from_value, json};
        let good = json!({"source_serial":71,"col":3,"row":2});
        assert_eq!(from_value::<CopyPoint>(good).unwrap(), point(71, 3, 2));
        assert!(serde_json::from_str::<CopyPoint>(
            r#"{"source_serial":71,"source_serial":72,"col":3,"row":2}"#
        )
        .is_err());
        for action in [Action::Remove, Action::Copy { left: 3, top: 2 }] {
            assert_eq!(from_value::<Action>(json!(action)).unwrap(), action);
        }
        for bad in [
            json!({"source_serial":71,"col":3,"row":2,"id":"dragon_egg"}),
            json!({"source_serial":71,"col":3}),
            json!({"source_serial":"71","col":3,"row":2}),
            json!({"source_serial":71,"col":-1,"row":2}),
            json!([71, 3, 2]),
        ] {
            assert!(from_value::<CopyPoint>(bad.clone()).is_err(), "{bad}");
        }
        for bad in [
            json!({"kind":"copy","left":3,"top":2,"copy_points":[]}),
            json!({"kind":"remove","left":3}),
        ] {
            assert!(from_value::<Action>(bad.clone()).is_err(), "{bad}");
        }
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn historical_clean_room_removed_only_the_portal_and_its_door() {
        let read = |tsv: &str| {
            tsv.lines()
                .skip(1)
                .map(|line| {
                    let f = line.split('\t').collect::<Vec<_>>();
                    let coord = |i: usize| f[i].parse::<f64>().unwrap().floor() as usize;
                    a(f[1], coord(3), coord(4))
                })
                .collect::<Vec<_>>()
        };
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/research/portal-clean-room-20261026/deletion-20261026");
        let original = std::fs::read_to_string(folder.join("pre_delete_objects.tsv")).unwrap();
        let later = std::fs::read_to_string(folder.join("post_delete_recheck_objects.tsv")).unwrap();
        let before = read(&original);
        let after = read(&later);
        let ids = before
            .iter()
            .enumerate()
            .filter_map(|(i, a)| matches!((a.col, a.row), (116, 74) | (108, 74)).then_some(i))
            .collect::<Vec<_>>();
        assert_eq!(ids.len(), 2);
        let room = Area {
            left: 104,
            top: 66,
            right: 126,
            bottom: 79,
        };
        let p = project(230, 100, &before, room, &ids, Action::Remove).unwrap();
        let diff = compare(&p.expected, &after);
        assert!(diff.missing.is_empty() && diff.unexpected.is_empty());
        assert_eq!(p.expected.len(), before.len() - 2);
        assert!(p.expected.iter().any(|a| (a.col, a.row) == (65, 79)));
        let mut remaining = after;
        remaining.push(before[ids[0]].clone());
        assert_eq!(
            compare(&p.expected, &remaining).unexpected,
            [before[ids[0]].clone()]
        );
    }
}
