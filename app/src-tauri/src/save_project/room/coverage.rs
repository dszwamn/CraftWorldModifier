//! Reconstruct the displayed footprint from the decoded, post-removal file.
//! A rectangle is only used to count unchanged cells and the one-cell rim.
//! This response is transient: it cannot change a plan or become an input.
use super::{json, Result, Value};
use ctw_structure::{object_plan::Area, save_map::SaveMap, save_objects::Observation};
use std::collections::BTreeSet;

const MISMATCH: &str = "实际副本与所选图层、保留范围或独立对象不一致";

pub(super) fn compare(
    original: (&SaveMap, &Observation),
    verified: (&SaveMap, &Observation),
    ids: &[u32],
    grid: &Value,
) -> Result<Value> {
    let (before, old) = original;
    let (after, kept) = verified;
    let area: Area = serde_json::from_value(grid["picked_room"]["selection"]["area"].clone())
        .map_err(|_| MISMATCH)?;
    let (w, h) = (before.width, before.height);
    if (w, h) != (after.width, after.height)
        || w.checked_mul(h) != Some(before.tiles.len())
        || before.tiles.len() != after.tiles.len()
        || before.names != after.names
        || area.right >= w
        || area.bottom >= h
        || area.left > area.right
        || area.top > area.bottom
        || old.rooms != kept.rooms
    {
        return Err(MISMATCH.into());
    }
    let inside = |x: usize, y: usize| {
        (area.left..=area.right).contains(&x) && (area.top..=area.bottom).contains(&y)
    };
    let chosen = ids.iter().copied().collect::<BTreeSet<_>>();
    let mut remaining = kept.objects.iter();
    let mut protected = BTreeSet::new();
    let mut retained = Vec::new();
    let mut removed = 0;
    for record in &old.objects {
        let anchor = record.anchor().filter(|a| inside(a.col, a.row));
        if chosen.contains(&record.serial) {
            if anchor.is_none() {
                return Err(MISMATCH.into());
            }
            removed += 1;
        } else {
            if remaining.next() != Some(record) {
                return Err(MISMATCH.into());
            }
            if let Some(a) = anchor {
                protected.insert(a.row * w + a.col);
                retained.push(record.serial);
            }
        }
    }
    if remaining.next().is_some() || removed == 0 || removed != chosen.len() || ids.len() != removed
    {
        return Err(MISMATCH.into());
    }
    let cols = area.right - area.left + 1;
    let rows = area.bottom - area.top + 1;
    let mut masks = vec![String::with_capacity(cols); rows];
    let mut cleared = [0usize; 2];
    let (mut cells, mut opposite, mut other, mut rim_cells, mut rim_layers) = (0, 0, 0, 0, 0);
    for (i, (&(f, b), &(ff, bb))) in before.tiles.iter().zip(&after.tiles).enumerate() {
        let (x, y) = (i % w, i / w);
        let occupied = usize::from(f != u16::MAX) + usize::from(b != u16::MAX);
        if !inside(x, y) {
            if (f, b) != (ff, bb) {
                return Err(MISMATCH.into());
            }
            if (area.left.saturating_sub(1)..=area.right + 1).contains(&x)
                && (area.top.saturating_sub(1)..=area.bottom + 1).contains(&y)
            {
                rim_cells += 1;
                rim_layers += occupied;
            }
            continue;
        }
        let mut bits = 0u8;
        for (side, (a, z)) in [(f, ff), (b, bb)].into_iter().enumerate() {
            if a != z {
                if z != u16::MAX || protected.contains(&i) {
                    return Err(MISMATCH.into());
                }
                bits |= 1 << side;
                cleared[side] += 1;
            }
        }
        if bits == 0 {
            other += occupied;
        } else {
            cells += 1;
            opposite += occupied - bits.count_ones() as usize;
        }
        masks[y - area.top].push(char::from(b'0' + bits));
    }
    if grid["front"] != cleared[0] || grid["inner"] != cleared[1] || grid["cells"] != cells {
        return Err(MISMATCH.into());
    }
    Ok(json!({"masks":masks,"retained_serials":retained,
        "opposite":opposite,"other":other,"rim_cells":rim_cells,"rim_layers":rim_layers,
        "outside_cells":before.tiles.len()-cols*rows}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_structure::save_objects::Object;
    #[test]
    fn retained_side_same_cell_record_and_clipped_rim_are_independent() {
        let empty = u16::MAX;
        let mut a = SaveMap {
            width: 4,
            height: 3,
            names: Default::default(),
            tiles: vec![(1, 2); 12],
        };
        a.tiles[1] = (empty, 3);
        let mut b = a.clone();
        b.tiles[0] = (empty, 2);
        b.tiles[1] = (empty, empty);
        let make = |serial, col, row| Object {
            id: "torch".into(),
            serial,
            col,
            row,
            marker: 7,
            on_map: true,
        };
        let original = Observation {
            objects: vec![make(4, 0, 0), make(5, 0, 1), make(6, 3, 2)],
            rooms: vec![],
        };
        let mut kept = original.clone();
        kept.objects.remove(0);
        let grid = json!({"picked_room":{"selection":{"area":{"left":0,"top":0,"right":1,"bottom":1}}},"front":1,"inner":1,"cells":2});
        let check = |b: &SaveMap, obs: &Observation, ids: &[u32]| {
            compare((&a, &original), (b, obs), ids, &grid)
        };
        assert_eq!(
            check(&b, &kept, &[4]).unwrap(),
            json!({"masks":["12","00"],"retained_serials":[5],
          "opposite":1,"other":4,"rim_cells":5,"rim_layers":10,"outside_cells":8})
        );
        for (pos, new) in [
            (2, (empty, 2)),
            (11, (empty, 2)),
            (0, (empty, 4)),
            (4, (empty, 2)),
        ] {
            let mut bad = b.clone();
            bad.tiles[pos] = new;
            assert!(check(&bad, &kept, &[4]).is_err());
        }
        let mut conflict = b.clone();
        conflict.tiles[0] = a.tiles[0];
        conflict.tiles[4] = (empty, 2);
        assert!(check(&conflict, &kept, &[4]).is_err());
        assert!(check(&b, &kept, &[4, 4]).is_err());
        kept.objects[0].marker += 1;
        assert!(check(&b, &kept, &[4]).is_err());
    }
}
