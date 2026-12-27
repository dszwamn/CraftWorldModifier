use super::*;

fn samples(mut test: impl FnMut(&[u8], usize)) {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    for path in paths.split('|').filter(|s| !s.is_empty()) {
        let raw = std::fs::read(path).unwrap();
        // Fixture helper only. The application passes the result of save_table.
        let first = raw
            .windows(9)
            .position(|n| n == b"\x05\0\0\0dirt\0")
            .unwrap();
        test(&raw, first - 4);
    }
}

#[test]
fn configured_drop_tables() {
    let mut totals = [0usize; 6];
    samples(|raw, at| {
        let frame = inspect(raw, at).unwrap();
        totals[0] += 1;
        totals[1] += frame.rows.len();
        totals[2] += frame.rows.iter().filter(|r| r.protection.is_none()).count();
        totals[3] += usize::from(frame.rows.is_empty());
        totals[4] += usize::from(raw[..4] == 0x276u32.to_le_bytes());
        totals[5] += usize::from(raw[4..8] == 2u32.to_le_bytes());
        assert_eq!(
            first_record(raw, at - 4).unwrap() + RECORD_SIZE * frame.rows.len(),
            at - 4
        );
        assert!(frame.rows.iter().all(|r| frame.stock.contains_key(&r.id)));
        if totals[0] == 1 {
            let start = first_record(raw, at - 4).unwrap();
            assert!(!frame.rows.is_empty());
            for i in [
                start - 4,
                start,
                start + 74,
                start + 117,
                start + 158,
                start + 165,
                at - 4,
                at - 8,
            ] {
                let mut invalid = raw.to_vec();
                invalid[i] ^= 16;
                assert!(
                    Table::read(&invalid, at, frame.width, frame.height, raw.len()).is_err(),
                    "{i}"
                );
            }
        }
    });
    eprintln!("files/records/candidates/empty/recent/secondary {totals:?}");
}

#[test]
fn no_unspecified_record_can_be_selected() {
    let err = |raw: &[u8], at| first_record(raw, at).is_err();
    assert!(err(&[], 0));
    assert!(err(&[0; 16], 11));
    let mut raw = vec![0; 16 + RECORD_SIZE];
    raw[12..16].copy_from_slice(&1u32.to_le_bytes());
    let last = raw.len();
    raw[last - 4..].copy_from_slice(&(last as u32).to_le_bytes());
    raw[last - 11..last - 4].copy_from_slice(&TAG);
    assert_eq!(first_record(&raw, last), Ok(16));
    raw[last - 4..].fill(0);
    assert!(err(&raw, last));
    assert!(collect(&[], 0, &[]).is_err());
    assert!(collect(&[], 0, &[42, 42]).is_err());
    assert!(Table::read(&[], usize::MAX, 1, 1, 0).is_err());
}

#[test]
fn configured_collection_and_inventory() {
    let mut totals = [0usize; 6];
    let mut full = false;
    let mut one = false;
    samples(|raw, at| {
        let frame = inspect(raw, at).unwrap();
        let ready = frame
            .rows
            .iter()
            .filter(|r| r.protection.is_none())
            .map(|r| r.serial)
            .collect::<Vec<_>>();
        if ready.is_empty() {
            return;
        }
        let large = frame.rows.len() > 6000;
        let recent = raw[..4] == 0x276u32.to_le_bytes();
        let secondary = raw[4..8] == 2u32.to_le_bytes();
        let all = large && !full || secondary || ready.len() == 1;
        let select = if all { &ready[..] } else { &ready[..1] };
        let review = collect(raw, at, select).unwrap();
        let next = inspect(&review.bytes, at - select.len() * RECORD_SIZE).unwrap();
        assert_eq!(next.rows.len(), frame.rows.len() - select.len());
        assert_eq!(next.rows.len(), review.kept);
        let mut expected = frame.stock.clone();
        let set = select.iter().copied().collect::<BTreeSet<_>>();
        for r in &frame.rows {
            if set.contains(&r.serial) {
                *expected.get_mut(&r.id).unwrap() += 1;
            }
        }
        assert_eq!(next.stock, expected);
        assert_eq!(review.added.values().sum::<u32>() as usize, select.len());
        if !one {
            one = true;
            assert!(collect(raw, at, &[0]).is_err());
            let mut saturated = raw.to_owned();
            let t = Table::read(raw, at, frame.width, frame.height, raw.len()).unwrap();
            let id = &frame
                .rows
                .iter()
                .find(|r| r.serial == select[0])
                .unwrap()
                .id;
            let pos = t.offsets[id];
            saturated[pos..pos + 4].copy_from_slice(&MAX_STOCK.to_le_bytes());
            assert!(collect(&saturated, at, select).is_err());
        }
        if large && !full || secondary || recent {
            eprintln!("large={large} secondary={secondary} recent={recent} rows={} selected={} kept={} types={} same cell kept={} objects={} residents={} creatures={} quests={} links={}",frame.rows.len(),select.len(),review.kept,review.added.len(),review.same_cell_kept,review.objects,review.residents,review.creatures,review.quests,review.links);
        }
        if large && !full {
            let veto = frame.rows.iter().find(|r| r.protection.is_some()).unwrap();
            assert!(collect(raw, at, &[select[0], veto.serial]).is_err());
            full = true;
        }
        totals[0] += 1;
        totals[1] += select.len();
        totals[2] += review.kept;
        totals[3] += review.same_cell_kept;
        totals[4] += usize::from(next.rows.is_empty());
        totals[5] += review.links;
    });
    eprintln!("copies/added/retained/coincident kept/emptied/links {totals:?}");
}
