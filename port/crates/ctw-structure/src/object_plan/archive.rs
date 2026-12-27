//! Compare an archived projection against another full visible-anchor list.
//! Instances have no stable identity across sessions. Keep counts and the
//! exact (id, x, y) key so co-located neighbours cannot cancel one another.
use super::{counts, project, supported, Action, Anchor, Area, Projection};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, &'static str>;

pub fn rebuild(
    width: usize,
    height: usize,
    before: &[Anchor],
    area: Area,
    source: &[Anchor],
    action: Action,
) -> Result<Projection> {
    if before.len() > 20000 || source.is_empty() || source.len() > 512 {
        return Err("需要 1 至 512 个已选锚点和完整的对象列表");
    }
    let index: BTreeMap<_, _> = before.iter().enumerate().map(|(i, a)| (a, i)).collect();
    let indices = source
        .iter()
        .map(|a| index.get(a).copied().ok_or("已选对象不在原清单中"))
        .collect::<Result<Vec<_>>>()?;
    project(width, height, before, area, &indices, action)
}

/// Count-only archives have no record identities. Consume quantities by
/// (type, cell), keeping the user's source/destination pairs in input order.
/// Never use this to recover indices or to authorize a session operation.
pub fn rebuild_counts(
    width: usize,
    height: usize,
    before: &[Anchor],
    area: Area,
    source: &[Anchor],
    action: Action,
    points: Option<&[Anchor]>,
) -> Result<Projection> {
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
    if before.len() > 20000
        || before.iter().any(|a| {
            a.col >= width || a.row >= height || a.id.trim().is_empty() || a.id.len() > 128
        })
        || !(1..=512).contains(&source.len())
    {
        return Err("对象列表或选择数量无效");
    }
    if let Some(points) = points {
        let Action::Copy { left, top } = action else {
            return Err("逐个选点仅适用于复制方案");
        };
        if points.len() != source.len()
            || points.len() > 32
            || (points[0].col, points[0].row) != (left, top)
        {
            return Err("逐个选点的数量或首个落点不符");
        }
    }
    let inside = |a: &Anchor| {
        (area.left..=area.right).contains(&a.col) && (area.top..=area.bottom).contains(&a.row)
    };
    let mut remaining = counts(before);
    let mut origins = BTreeSet::new();
    for a in source {
        let n = remaining
            .get_mut(a)
            .filter(|n| **n > 0)
            .ok_or("来源数量超过原清单")?;
        if !inside(a) || ((points.is_some() || *n > 1) && !supported(a, action)) {
            return Err("来源不在选区内或该类型不支持此操作");
        }
        *n -= 1;
        origins.insert((a.col, a.row));
    }

    let mut copies = Vec::new();
    if let Action::Copy { left, top } = action {
        let x0 = source.iter().map(|a| a.col).min().unwrap();
        let y0 = source.iter().map(|a| a.row).min().unwrap();
        let mut occupied = before
            .iter()
            .map(|a| (a.col, a.row))
            .collect::<BTreeSet<_>>();
        for (i, a) in source.iter().enumerate() {
            let (col, row) = match points {
                Some(p) if p[i].id == a.id => (p[i].col, p[i].row),
                Some(_) => return Err("复制落点与来源类型或顺序不符"),
                None => (
                    left.checked_add(a.col - x0).ok_or("复制目标超出地图宽度")?,
                    top.checked_add(a.row - y0).ok_or("复制目标超出地图高度")?,
                ),
            };
            if col >= width || row >= height || !occupied.insert((col, row)) {
                return Err("复制落点越界、重复或已被占用");
            }
            copies.push(Anchor {
                id: a.id.clone(),
                col,
                row,
            });
        }
    }

    let mut expected = if action == Action::Remove {
        Vec::new()
    } else {
        before.to_vec()
    };
    let mut unselected_inside = 0;
    let mut shared_cells = Vec::new();
    for (a, n) in remaining {
        if action == Action::Remove {
            expected.extend(std::iter::repeat_n(a.clone(), n));
        }
        if inside(a) {
            unselected_inside += n;
            if origins.contains(&(a.col, a.row)) {
                shared_cells.extend(std::iter::repeat_n(a.clone(), n));
            }
        }
    }
    expected.extend(copies.iter().cloned());
    Ok(Projection {
        area,
        action,
        source: source.to_vec(),
        copies,
        expected,
        unselected_inside,
        unselected_outside: before.len() - source.len() - unselected_inside,
        shared_cells,
    })
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Target,
    Origin,
    Shared,
    Inside,
    Outside,
}

#[derive(Debug, Serialize)]
pub struct Row {
    pub anchor: Anchor,
    pub role: Role,
    pub before: usize,
    pub expected: usize,
    pub actual: usize,
}
#[derive(Debug, Serialize, Default)]
pub struct Overview {
    pub targets: usize,
    pub matched: usize,
    pub unchanged: usize,
    pub repeated: usize,
    pub protected_loss: usize,
    pub protected_gain: usize,
    pub rows: Vec<Row>,
}

pub fn compare_lists(before: &[Anchor], projection: &Projection, actual: &[Anchor]) -> Overview {
    compare_anchors(
        before,
        projection.area,
        &projection.source,
        &projection.copies,
        &projection.expected,
        actual,
    )
}

/// A batch may use a single prototype for several unrelated positions. It
/// has no single translation, unlike the rectangular copy selection.
pub fn compare_anchors(
    before: &[Anchor],
    area: Area,
    source: &[Anchor],
    copies: &[Anchor],
    expected: &[Anchor],
    actual: &[Anchor],
) -> Overview {
    let mut all = BTreeMap::<&Anchor, [usize; 3]>::new();
    for (n, layer) in [before, expected, actual].into_iter().enumerate() {
        for a in layer {
            all.entry(a).or_default()[n] += 1;
        }
    }
    let origins = source.iter().collect::<BTreeSet<_>>();
    let cells = source
        .iter()
        .chain(copies)
        .map(|a| (a.col, a.row))
        .collect::<BTreeSet<_>>();
    let mut out = Overview::default();
    for (a, [old, wanted, now]) in all {
        let role = if old != wanted {
            out.targets += 1;
            // A partial removal can leave other identical records at the
            // same anchor. Count any loss beyond the selected quantity.
            if wanted < old {
                out.protected_loss += wanted.saturating_sub(now);
            }
            if now == wanted {
                out.matched += 1
            } else if now == old {
                out.unchanged += 1
            } else {
                out.repeated += 1
            }
            Role::Target
        } else {
            out.protected_loss += old.saturating_sub(now);
            out.protected_gain += now.saturating_sub(old);
            if origins.contains(a) {
                Role::Origin
            } else if cells.contains(&(a.col, a.row)) {
                Role::Shared
            } else if (area.left..=area.right).contains(&a.col)
                && (area.top..=area.bottom).contains(&a.row)
            {
                Role::Inside
            } else {
                Role::Outside
            }
        };
        out.rows.push(Row {
            anchor: a.clone(),
            role,
            before: old,
            expected: wanted,
            actual: now,
        });
    }
    out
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
        left: 1,
        top: 1,
        right: 5,
        bottom: 5,
    };

    #[test]
    fn counted_points_follow_selection_order_and_preserve_all_neighbours() {
        use super::super::{project_session, CopyPoint};
        let egg = a("dragon_egg", 2, 2);
        let chest = a("scroll_chest", 4, 3);
        let all = [
            egg.clone(),
            egg.clone(),
            egg.clone(),
            chest.clone(),
            a("tree", 2, 2),
            a("rock", 7, 3),
        ];
        let action = Action::Copy { left: 9, top: 6 };
        let points = [(4, 9, 6), (3, 0, 0), (1, 6, 1)].map(|(source_serial, col, row)| CopyPoint {
            source_serial,
            col,
            row,
        });
        let live = project_session(
            (10, 8),
            &all,
            AREA,
            &[3, 2, 0],
            action,
            Some(&[Some(1), Some(2), Some(3), Some(4), None, None]),
            Some(&points),
        )
        .unwrap();
        let plan =
            rebuild_counts(10, 8, &all, AREA, &live.source, action, Some(&live.copies)).unwrap();
        assert_eq!(plan, live);
        assert_eq!(
            plan.copies,
            [
                a("scroll_chest", 9, 6),
                a("dragon_egg", 0, 0),
                a("dragon_egg", 6, 1)
            ]
        );
        assert_eq!(plan.shared_cells, [egg.clone(), all[4].clone()]);
        let mut later = plan.expected.clone();
        later.reverse();
        assert_eq!(compare_lists(&all, &plan, &later).matched, 3);
        later.pop();
        later.push(plan.copies[1].clone());
        let check = compare_lists(&all, &plan, &later);
        assert_eq!(
            (check.matched, check.repeated, check.protected_loss),
            (2, 1, 1)
        );
        // A count match must never unlock selection by an ambiguous anchor.
        assert!(rebuild(10, 8, &all, AREA, &all[..1], action).is_err());
        assert!(project_session(
            (10, 8),
            &all,
            AREA,
            &[3, 2, 0],
            action,
            Some(&[Some(1), None, Some(3), Some(4), None, None]),
            Some(&points)
        )
        .is_err());
    }

    #[test]
    fn counted_partial_removal_and_translation_do_not_infer_instance_identity() {
        let egg = a("dragon_egg", 2, 2);
        let all = [egg.clone(), a("tree", 2, 2), egg.clone(), egg.clone()];
        let chosen = &all[2..];
        let plan = rebuild_counts(10, 8, &all, AREA, chosen, Action::Remove, None).unwrap();
        assert_eq!(plan.expected, all[..2]);
        let check = compare_lists(&all, &plan, &all[1..2]);
        assert_eq!(
            (check.targets, check.repeated, check.protected_loss),
            (1, 1, 1)
        );
        let action = Action::Copy { left: 6, top: 3 };
        let single = rebuild_counts(10, 8, &all, AREA, &all[..1], action, None).unwrap();
        assert_eq!(single.copies, [a("dragon_egg", 6, 3)]);
        assert_eq!(single.shared_cells, [egg.clone(), egg, all[1].clone()]);
        assert!(rebuild_counts(10, 8, &all, AREA, chosen, action, None).is_err());
        assert!(rebuild_counts(
            10,
            8,
            &all,
            AREA,
            &all[..1],
            Action::Copy {
                left: usize::MAX,
                top: 0
            },
            None
        )
        .is_err());
    }

    #[test]
    fn counted_points_reject_invalid_shapes_sources_bounds_and_collisions() {
        let all = [
            a("dragon_egg", 2, 2),
            a("scroll_chest", 5, 3),
            a("tree", 7, 3),
        ];
        let action = Action::Copy { left: 9, top: 6 };
        let dest = [a("scroll_chest", 9, 6), a("dragon_egg", 1, 0)];
        let source = [all[1].clone(), all[0].clone()];
        let attempt = |src: &[Anchor], op, points: &[Anchor]| {
            rebuild_counts(10, 8, &all, AREA, src, op, Some(points))
        };
        assert!(attempt(&source, action, &dest).is_ok());
        assert!(attempt(&[], action, &[]).is_err());
        assert!(attempt(&source, action, &dest[..1]).is_err());
        assert!(attempt(&source, Action::Remove, &dest).is_err());
        assert!(attempt(&source, Action::Copy { left: 0, top: 6 }, &dest).is_err());
        assert!(attempt(&all[..2], action, &dest).is_err());
        assert!(attempt(&[source[0].clone(), a("dragon_egg", 2, 3)], action, &dest).is_err());
        for bad in [
            a("dragon_egg", 9, 6),
            a("dragon_egg", 2, 2),
            a("dragon_egg", 7, 3),
            a("dragon_egg", 10, 1),
            a("dragon_egg", 1, 8),
            a("scroll_chest", 1, 0),
        ] {
            assert!(attempt(&source, action, &[dest[0].clone(), bad]).is_err());
        }
        let double = [all[1].clone(), all[1].clone()];
        assert!(attempt(&double, action, &[dest[0].clone(), a("scroll_chest", 1, 0)]).is_err());
        for bad in [
            Area { right: 4, ..AREA },
            Area { left: 6, ..AREA },
            Area { bottom: 8, ..AREA },
        ] {
            assert!(rebuild_counts(10, 8, &all, bad, &source, action, Some(&dest)).is_err());
        }
        for id in ["home", "portal", "unknown"] {
            let input = [a(id, 2, 2)];
            assert!(
                rebuild_counts(10, 8, &input, AREA, &input, action, Some(&[a(id, 9, 6)])).is_err()
            );
        }
        let many = vec![all[0].clone(); 33];
        let points = (0..33)
            .map(|col| a("dragon_egg", col, 0))
            .collect::<Vec<_>>();
        let batch = |n| {
            rebuild_counts(
                33,
                8,
                &many,
                AREA,
                &many[..n],
                Action::Copy { left: 0, top: 0 },
                Some(&points[..n]),
            )
        };
        assert_eq!(batch(32).unwrap().copies.len(), 32);
        assert!(batch(33).is_err());
    }

    #[test]
    fn disk_ordinals_preserve_duplicates_without_changing_visible_anchor_rules() {
        use super::super::project_records;
        let all = [
            a("door", 2, 2),
            a("tree", 2, 2),
            a("door", 2, 2),
            a("rock", 7, 3),
        ];
        let draft = project_records(10, 8, &all, &[2], Action::Remove).unwrap();
        assert_eq!(
            draft.expected,
            [all[0].clone(), all[1].clone(), all[3].clone()]
        );
        assert_eq!(draft.shared_cells, &all[..2]);
        assert!(rebuild(10, 8, &all, AREA, &all[..1], Action::Remove).is_err());
        let after = compare_lists(&all, &draft, &draft.expected);
        assert_eq!((after.matched, after.protected_loss), (1, 0));
        let over = compare_lists(&all, &draft, &[all[1].clone(), all[3].clone()]);
        assert_eq!((over.matched, over.protected_loss), (0, 1));
        let both = project_records(10, 8, &all, &[0, 2], Action::Remove).unwrap();
        assert_eq!(both.source.len(), 2);
        assert_eq!(compare_lists(&all, &both, &both.expected).targets, 1);
        let copy = Action::Copy { left: 6, top: 2 };
        assert!(project_records(10, 8, &all, &[0, 2], copy).is_err());
        let p = project_records(10, 8, &all, &[2], copy).unwrap();
        assert_eq!(p.copies, [a("door", 6, 2)]);
        assert_eq!(&p.expected[..4], &all);
        for bad in [vec![], vec![4], vec![2, 0], vec![1, 1], vec![usize::MAX]] {
            assert!(project_records(10, 8, &all, &bad, Action::Remove).is_err());
        }
    }

    #[test]
    fn compare_removal_keeps_same_cell_and_other_instances_separate() {
        let all = [
            a("door", 2, 2),
            a("tree", 2, 2),
            a("door", 4, 3),
            a("door", 9, 2),
            a("door", 9, 2),
        ];
        let p = rebuild(10, 8, &all, AREA, &all[0..1], Action::Remove).unwrap();
        let actual = [a("door", 4, 3), a("door", 9, 2), a("torch", 2, 2)];
        let out = compare_lists(&all, &p, &actual);
        assert_eq!(
            (out.targets, out.matched, out.unchanged, out.repeated),
            (1, 1, 0, 0)
        );
        assert_eq!((out.protected_loss, out.protected_gain), (2, 1));
        assert_eq!(
            out.rows.iter().filter(|r| r.role == Role::Shared).count(),
            2
        );
        let other = out.rows.iter().find(|r| r.role == Role::Outside).unwrap();
        assert_eq!((other.before, other.expected, other.actual), (2, 2, 1));
        assert_eq!(compare_lists(&all, &p, &all).unchanged, 1);
        assert_eq!(
            compare_lists(&all, &p, &[all[0].clone(), all[0].clone()]).repeated,
            1
        );
    }

    #[test]
    fn copy_requires_distinct_destinations_and_preserves_origins() {
        let all = [a("a", 3, 2), a("b", 5, 1), a("rock", 7, 3)];
        let to = Action::Copy { left: 6, top: 5 };
        let selected = [all[1].clone(), all[0].clone()];
        let p = rebuild(10, 8, &all, AREA, &selected, to).unwrap();
        assert_eq!(p.copies, [a("b", 8, 5), a("a", 6, 6)]);
        let actual = [
            a("a", 3, 2),
            a("b", 8, 5),
            a("rock", 7, 3),
            a("stone", 6, 6),
        ];
        let out = compare_lists(&all, &p, &actual);
        assert_eq!(
            (out.targets, out.matched, out.unchanged, out.repeated),
            (2, 1, 1, 0)
        );
        assert_eq!((out.protected_loss, out.protected_gain), (1, 1));
        assert_eq!(
            out.rows.iter().filter(|r| r.role == Role::Origin).count(),
            2
        );
        assert_eq!(
            out.rows.iter().filter(|r| r.role == Role::Shared).count(),
            1
        );
        assert!(rebuild(10, 8, &all, AREA, &[a("a", 1, 1)], to).is_err());
        assert!(rebuild(10, 8, &all, AREA, &[all[0].clone(), all[0].clone()], to).is_err());
        assert!(rebuild(
            10,
            8,
            &all,
            AREA,
            &selected,
            Action::Copy { left: 5, top: 3 }
        )
        .is_err());
        assert!(rebuild(
            10,
            8,
            &all,
            AREA,
            &selected,
            Action::Copy { left: 9, top: 6 }
        )
        .is_err());
    }
}
