use super::*;

#[test]
fn configured_full_file_removals_preserve_every_other_record_and_layer() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 12];
    let mut issues = Vec::new();
    let mut reasons = BTreeMap::new();
    for (i, file) in paths.split('|').filter(|s| !s.is_empty()).enumerate() {
        let raw = std::fs::read(file).unwrap();
        let before = match World::read(&raw) {
            Ok(x) => x,
            Err(e) => {
                issues.push((i, e));
                continue;
            }
        };
        let all = &before.obs.objects;
        let ids = all
            .iter()
            .filter(|o| o.anchor().is_some())
            .map(|o| o.serial)
            .collect();
        let blocked = protected(&raw, all, &before.table.records, &ids);
        for &reason in blocked.values() {
            *reasons.entry(reason).or_insert(0) += 1;
        }
        let picked = all
            .iter()
            .filter(|o| ids.contains(&o.serial) && !blocked.contains_key(&o.serial))
            .map(|o| o.serial)
            .collect::<Vec<_>>();
        if let Some((&id, &reason)) = blocked.first_key_value() {
            let mut rejected = vec![id];
            rejected.extend(picked.first());
            assert_eq!(remove_copy(&raw, &rejected).unwrap_err(), reason);
        }
        if picked.is_empty() {
            totals[11] += 1;
            continue;
        }
        let mut changed = 0;
        for chunk in picked.chunks(512) {
            let (copy, proof) = remove_copy(&raw, chunk).unwrap();
            assert_eq!(proof.removed, chunk.len());
            assert_eq!(raw.len() - copy.len(), proof.removed_bytes);
            assert!(proof.rewritten_bytes >= 1 + proof.relocated_links);
            assert!(proof.rewritten_bytes <= 4 + 4 * proof.relocated_links);
            assert_eq!(proof.restored_sha256, format!("{:x}", Sha256::digest(&raw)));
            let (map, obs) = super::super::decode(&copy).unwrap();
            assert_eq!(before.map, map);
            assert_eq!(before.obs.rooms, obs.rooms);
            assert!(all
                .iter()
                .filter(|o| !chunk.contains(&o.serial))
                .eq(obs.objects.iter()));
            let (_, cells) = save_map::decode_located(&raw).unwrap();
            let mut painted = raw.clone();
            let mut expected = copy.clone();
            let range = cells..cells + before.map.tiles.len() * super::super::CELL;
            for data in [&mut painted, &mut expected] {
                for cell in data[range.clone()].chunks_exact_mut(super::super::CELL) {
                    cell[..4].fill(0xff);
                }
            }
            let projected = remove_from_project(&raw, &painted, chunk).unwrap();
            assert!(projected.bytes == expected);
            assert_eq!(
                projected.map,
                save_map::decode_copy_environment(&raw, &painted).unwrap()
            );
            assert_eq!(projected.remaining, obs);
            assert_eq!(
                projected.proof.restored_sha256,
                format!("{:x}", Sha256::digest(&painted))
            );
            if i == 0 {
                for offset in [0, cells + 4, cells + 11, cells + 21] {
                    let mut bad = painted.clone();
                    bad[offset] ^= 1;
                    assert!(remove_from_project(&raw, &bad, chunk).is_err());
                }
                assert!(remove_from_project(&raw, &painted[..cells + 1], chunk).is_err());
                assert!(remove_from_project(&raw, &painted, &[]).is_err());
            }
            changed += proof.removed;
            for (t, v) in totals.iter_mut().zip([
                1,
                proof.removed,
                proof.retained,
                proof.same_cell_kept,
                proof.removed_bytes,
                proof.relocated_links,
                proof.residents,
                proof.creatures,
                proof.quests,
                proof.globals,
                proof.tiles,
            ]) {
                *t += v;
            }
        }
        assert_eq!(changed + blocked.len(), ids.len());
    }
    eprintln!("full saves/removed/kept/same_cell/bytes/links/residents/creatures/quests/globals/tiles/no_fit {totals:?} blocked {reasons:?}");
    assert!(issues.is_empty(), "{issues:?}");
    assert!(totals[0] > 0);
}
