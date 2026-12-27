use super::*;

fn inventory(raw: &[u8]) -> usize {
    raw.windows(9)
        .position(|n| n == b"\x05\0\0\0dirt\0")
        .unwrap()
        - 4
}

#[test]
fn known_pairs_and_configured_world_copies() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 10];
    let mut kinds = BTreeSet::new();
    let mut conflict = false;
    for file in paths.split('|').filter(|p| !p.is_empty()) {
        let raw = std::fs::read(file).unwrap();
        let world = World::read(&raw).unwrap();
        let at = inventory(&raw);
        totals[0] += 1;
        if world.tail.allocation.largest_global >= world.tail.allocation.next {
            assert!(Counter::read(&raw, &world, at).is_err());
            totals[1] += 1;
            continue;
        }
        let count = Counter::read(&raw, &world, at).unwrap();
        let mut by_kind = BTreeMap::new();
        for (o, r) in world.obs.objects.iter().zip(&world.table.records) {
            if !profile::TYPES.contains(&o.id.as_str()) {
                continue;
            }
            if let Err(e) = profile::check(&raw, o, r) {
                eprintln!("unsupported {} #{} {e}", o.id, o.serial);
                continue;
            }
            by_kind.entry(o.id.clone()).or_insert(o.serial);
        }
        if by_kind.is_empty() {
            continue;
        }
        let ids = by_kind.values().copied().collect::<Vec<_>>();
        let excluded = removal_protection(&raw, &ids).unwrap();
        let mut selected = by_kind
            .iter()
            .filter(|(_, s)| !excluded.contains_key(s))
            .map(|(_, s)| *s)
            .collect::<Vec<_>>();
        if selected.is_empty() {
            continue;
        }
        // The same source should produce two distinct records.
        selected.push(selected[0]);
        let (grid, env) = save_map::decode_environment(&raw).unwrap();
        let mut targets = Vec::new();
        for (i, &(a, b)) in grid.tiles.iter().enumerate() {
            if (a, b) != (u16::MAX, u16::MAX) || env.water[i] != 0 {
                continue;
            }
            let (col, row) = (i % grid.width, i / grid.width);
            if world.table.records.iter().any(|r| {
                let [l, t, x, y] = blocked_bounds(&raw, r).unwrap();
                (l..=x).contains(&(col as i32)) && (t..=y).contains(&(row as i32))
            }) {
                continue;
            }
            targets.push(Target {
                serial: selected[targets.len()],
                col,
                row,
            });
            if targets.len() == selected.len() {
                break;
            }
        }
        if targets.len() != selected.len() {
            continue;
        }
        let (copy, proof) = place_copy(&raw, at, &targets)
            .unwrap_or_else(|e| panic!("file={file} {} {e}", count.next));
        assert_eq!(proof.first, count.next);
        assert_eq!(proof.next - count.next, targets.len() as u32);
        assert_eq!(proof.rows.len(), targets.len());
        assert_eq!(proof.restored_sha256, format!("{:x}", Sha256::digest(&raw)));
        let read = World::read(&copy).unwrap();
        assert_eq!(read.tail.allocation.next, proof.next);
        let markers = read.obs.objects[proof.original..]
            .iter()
            .map(|o| o.marker)
            .collect::<BTreeSet<_>>();
        assert_eq!(markers.len(), targets.len());
        assert_eq!(read.obs.objects[..proof.original], world.obs.objects);
        let fresh = proof.rows.iter().map(|r| r.serial).collect::<Vec<_>>();
        let (restored, receipt) = remove_added_copy(&raw, &copy, at, &fresh).unwrap();
        assert_eq!(restored, raw);
        assert_eq!(receipt.retained, world.obs.objects.len());
        assert!(remove_added_copy(&raw, &copy, at, &[proof.rows[0].source]).is_err());
        assert!(remove_added_copy(&raw, &copy, at, &[fresh[0], fresh[0]]).is_err());
        assert!(remove_added_copy(&raw, &copy, at, &[]).is_err());
        if fresh.len() > 1 {
            let (subset, receipt) = remove_added_copy(&raw, &copy, at, &fresh[..1]).unwrap();
            let kept = World::read(&subset).unwrap();
            assert_eq!(receipt.removed, 1);
            assert_eq!(
                kept.obs.objects[proof.original..],
                read.obs.objects[proof.original + 1..]
            );
            assert_eq!(Counter::read(&subset, &kept, at).unwrap().next, proof.next);
        }
        for row in &proof.rows {
            kinds.insert(row.id.clone());
        }
        if !conflict {
            let first = targets[0];
            assert_eq!(
                place_copy(&raw, at, &targets).unwrap(),
                (copy.clone(), proof.clone())
            );
            assert!(place_copy(&raw, at, &[first, first]).is_err());
            assert!(place_copy(
                &raw,
                at,
                &[Target {
                    col: grid.width,
                    ..first
                }]
            )
            .is_err());
            assert!(place_copy(&raw, at, &[Target { serial: 0, ..first }]).is_err());
            assert!(place_copy(&raw, at, &[first; 513]).is_err());
            let src = world
                .obs
                .objects
                .iter()
                .position(|o| o.serial == first.serial)
                .unwrap();
            let o = &world.obs.objects[src];
            assert!(place_copy(
                &raw,
                at,
                &[Target {
                    col: o.col as usize,
                    row: o.row as usize,
                    ..first
                }]
            )
            .is_err());
            let other = world
                .obs
                .objects
                .iter()
                .find(|o| !profile::TYPES.contains(&o.id.as_str()))
                .unwrap();
            assert!(place_copy(
                &raw,
                at,
                &[
                    first,
                    Target {
                        serial: other.serial,
                        ..targets[1]
                    }
                ]
            )
            .is_err());
            let mut bad = raw.clone();
            bad[world.tail.allocation.offset] ^= 1;
            assert!(place_copy(&bad, at, &targets).is_err());
            let pos = world.table.records[src].placement.serial_at;
            bad = raw.clone();
            bad[pos + 4..pos + 8].copy_from_slice(&1u32.to_le_bytes());
            assert!(place_copy(&bad, at, &targets).is_err());
            bad = raw.clone();
            bad[world.table.records[src].placement.marker_at - 9] = 1;
            assert!(place_copy(&bad, at, &targets).is_err());
            let mut follow = first;
            follow.col += 10;
            let (_, chained) = place_copy(&copy, at, &[follow]).unwrap();
            assert_eq!(chained.first, proof.next);
            conflict = true;
        }
        for (i, n) in [
            1,
            targets.len(),
            proof.original,
            proof.residents,
            proof.creatures,
            proof.quests,
            (raw[4] == 2) as usize,
            (raw[0] == 0x76) as usize,
        ]
        .into_iter()
        .enumerate()
        {
            totals[i + 2] += n;
        }
        if totals[2] == 1 || raw[4] == 2 || raw[0] == 0x76 {
            eprintln!(
                "next={} -> {} {:?} kept={} creatures={} quests={}",
                proof.first, proof.next, proof.rows, proof.original, proof.creatures, proof.quests
            );
        }
    }
    eprintln!("files/blocked/placed/new/kept/people/creatures/quests/secondary/recent {totals:?} {kinds:?}");
    assert!(conflict);
}
