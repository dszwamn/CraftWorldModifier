use super::*;

#[test]
fn repeated_sources_and_unselected_records_survive_full_rehearsal() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0; 8];
    for file in paths.split('|').filter(|s| !s.is_empty()) {
        let raw = std::fs::read(file).unwrap();
        let (grid, obs) = crate::save_objects::decode(&raw).unwrap();
        let occupied = obs
            .objects
            .iter()
            .map(|o| (o.col as usize, o.row as usize))
            .collect::<BTreeSet<_>>();
        let selected = obs
            .objects
            .iter()
            .filter(|o| o.anchor().is_some())
            .take(15)
            .collect::<Vec<_>>();
        if selected.is_empty() {
            continue;
        }
        let targets = selected
            .iter()
            .chain(selected.iter().take(1))
            .zip(
                (0..grid.tiles.len())
                    .map(|i| (i % grid.width, i / grid.width))
                    .filter(|p| !occupied.contains(p)),
            )
            .map(|(o, (col, row))| Target {
                serial: o.serial,
                col,
                row,
            })
            .collect::<Vec<_>>();
        let result = rehearse(&raw, &targets).unwrap();
        assert_eq!(result.original, obs.objects.len());
        assert_eq!(result.positions.len(), targets.len());
        assert_eq!(
            result.restored_sha256,
            format!("{:x}", Sha256::digest(&raw))
        );
        for (k, p) in result.positions.iter().enumerate() {
            assert_eq!(p.serial, targets[k].serial);
            assert_eq!((p.col, p.row), (targets[k].col, targets[k].row));
            assert!(
                p.rect[0] <= p.col as i32
                    && p.rect[2] >= p.col as i32
                    && p.rect[1] <= p.row as i32
                    && p.rect[3] >= p.row as i32
            );
        }
        if totals[0] == 0 {
            let one = targets[0];
            assert!(rehearse(&raw, &[one, one]).is_err());
            assert!(rehearse(
                &raw,
                &[Target {
                    col: grid.width,
                    ..one
                }]
            )
            .is_err());
            assert!(rehearse(&raw, &[Target { serial: 0, ..one }]).is_err());
            assert!(rehearse(
                &raw,
                &[Target {
                    col: selected[0].col as usize,
                    row: selected[0].row as usize,
                    ..one
                }]
            )
            .is_err());
            assert!(rehearse(&raw, &vec![one; 513]).is_err());
            assert!(rehearse(&raw[..raw.len() - 5], &targets).is_err());
        }
        for (k, n) in [
            1,
            result.inserted,
            result.original,
            result.tiles,
            result.rooms,
            result.residents,
            result.quests,
            result.links,
        ]
        .into_iter()
        .enumerate()
        {
            totals[k] += n;
        }
    }
    assert!(totals[0] > 0);
    eprintln!("whole rehearsal files/added/retained/tiles/rooms/residents/quests/links {totals:?}");
}
