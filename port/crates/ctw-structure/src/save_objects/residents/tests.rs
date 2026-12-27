use super::*;

#[test]
fn configured_gear_swaps_preserve_unknown_companions_and_every_neighbour() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0; 4];
    for file in paths.split('|').filter(|p| !p.is_empty()) {
        let raw = std::fs::read(file).unwrap();
        let rows = decode(&raw).unwrap();
        for row in &rows {
            totals[0] += 1;
            let a = row.equipment[6].1.as_str();
            let b = row.equipment[7].1.as_str();
            if !row.reserved_slot("item_1") && !row.reserved_slot("item_2") && a != b {
                let change = [("item_1", a, b), ("item_2", b, a)];
                let copy = equipment_copy(&raw, row.serial, &change).unwrap();
                let span = row.equipment_span.clone();
                assert_eq!(copy.len(), raw.len());
                assert!(copy[..span.start] == raw[..span.start]);
                assert!(copy[span.end..] == raw[span.end..]);
                let mut wanted = rows.clone();
                let unit = wanted.iter_mut().find(|s| s.serial == row.serial).unwrap();
                unit.equipment[6].1 = b.to_owned();
                unit.equipment[7].1 = a.to_owned();
                assert_eq!(decode(&copy).unwrap(), wanted);
                assert!(
                    equipment_copy(&copy, row.serial, &[("item_2", a, b), ("item_1", b, a)])
                        .unwrap()
                        == raw
                );
                totals[1] += 1;
                totals[2] += usize::from(a.len() != b.len());
            }
            if row.reserved_slot("axe") {
                totals[3] += 1;
            }
        }
        if let Some(row) = rows.first() {
            let id = row.serial;
            let current = row.equipment[0].1.as_str();
            for changes in [
                vec![],
                vec![("helmet", current, current)],
                vec![("helmet", current, "not an id")],
                vec![("unknown", current, "other")],
                vec![("helmet", "stale", "other")],
                vec![("helmet", current, "/")],
                vec![("helmet", current, "hat"), ("helmet", current, "hood")],
            ] {
                assert!(equipment_copy(&raw, id, &changes).is_err());
            }
            if row.reserved_slot("axe") {
                let old = &row.equipment[4].1;
                assert!(equipment_copy(&raw, id, &[("axe", old, &"x".repeat(old.len()))]).is_err());
            }
        }
    }
    eprintln!(
        "residents, accessory swaps, different lengths, protected companion slots: {totals:?}"
    );
    assert!(totals[0] > 0);
}

#[test]
fn configured_rosters_are_bounded_by_the_map_and_creatures() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 8];
    let mut failed = Vec::new();
    for (index, file) in paths.split('|').filter(|s| !s.is_empty()).enumerate() {
        let raw = std::fs::read(file).unwrap();
        let rows = match decode(&raw) {
            Ok(rows) => rows,
            Err(e) => {
                failed.push((index, e));
                continue;
            }
        };
        totals[0] += 1;
        totals[1] += rows.len();
        totals[2] += usize::from(rows.is_empty());
        for row in &rows {
            totals[3] += row.skills.len();
            totals[4] += usize::from(row.skills.is_empty());
            totals[5] += row.equipment.iter().filter(|v| !v.1.is_empty()).count();
            totals[6] += usize::from(!row.carried.is_empty());
            totals[7] += row.carried.len();
            assert_eq!(row.equipment.len(), 8);
            assert!(row.name_index < if row.female { 109 } else { 107 });
            if row.skills.is_empty() {
                continue;
            }
            let edits = row
                .skills
                .iter()
                .map(|s| {
                    (
                        s.id.as_str(),
                        s.value,
                        if s.value == 0.0 { 2.5 } else { 0.0 },
                    )
                })
                .collect::<Vec<_>>();
            let bytes = skill_copy(&raw, row.serial, &edits).unwrap();
            let mut expected = raw.clone();
            for (s, (_, _, v)) in row.skills.iter().zip(&edits) {
                expected[s.offset..s.offset + 4].copy_from_slice(&v.to_le_bytes());
            }
            assert_eq!(bytes.len(), raw.len());
            assert!(bytes == expected);
            let reversed = edits.iter().map(|&(k, a, b)| (k, b, a)).collect::<Vec<_>>();
            assert!(skill_copy(&bytes, row.serial, &reversed).unwrap() == raw);
        }
        if let Some(row) = rows.iter().find(|r| !r.skills.is_empty()) {
            let first = &row.skills[0];
            let id = first.id.as_str();
            let entry = (id, first.value, first.value + 1.);
            assert!(skill_copy(&raw, row.serial, &[entry, entry]).is_err());
            assert!(skill_copy(&raw, u32::MAX, &[entry]).is_err());
            assert!(skill_copy(&raw, row.serial, &[(id, first.value + 1., 0.)]).is_err());
            assert!(skill_copy(&raw, row.serial, &[("missing", first.value, 1.)]).is_err());
            for bad in [-1.0, f32::NAN, 100001., first.value] {
                assert!(skill_copy(&raw, row.serial, &[(id, first.value, bad)]).is_err());
            }
            let mut broken = raw.clone();
            broken[first.offset..first.offset + 4].copy_from_slice(&f32::INFINITY.to_le_bytes());
            assert!(decode(&broken).is_err());
        }
    }
    eprintln!("files, residents, empty, skills, no skill, equipped, with cargo, cargo: {totals:?}");
    assert!(failed.is_empty(), "{failed:?}");
    assert!(totals[0] > 0);
}

fn n(b: &mut Vec<u8>, x: u32) {
    b.extend(x.to_le_bytes());
}
fn f(b: &mut Vec<u8>, x: f32) {
    n(b, x.to_bits());
}
fn s(b: &mut Vec<u8>, x: &str) {
    n(b, x.len() as u32 + 1);
    b.extend(x.as_bytes());
    b.push(0);
}
fn close(b: &mut Vec<u8>, at: usize) {
    let size = b.len() as u32;
    b[at..at + 4].copy_from_slice(&size.to_le_bytes());
}
fn resident_fixture(buf: &mut Vec<u8>, serial: u32, female: bool) -> [usize; 5] {
    typed_fixture(
        buf,
        serial,
        if female { "worker_female" } else { "worker" },
        None,
    )
}
fn typed_fixture(buf: &mut Vec<u8>, serial: u32, kind: &str, tag: Option<&str>) -> [usize; 5] {
    s(buf, kind);
    buf.extend([0; 8]);
    for items in [vec!["wood", "wood"], vec!["soil"], vec![]] {
        n(buf, items.len() as u32);
        for item in items {
            s(buf, item);
        }
    }
    let slots = buf.len();
    n(buf, 8);
    for key in SLOT_KEYS {
        s(buf, if key == "helmet" { "cap" } else { "" });
        s(buf, if key == "boots" { "winter_shoes" } else { "" });
    }
    buf.extend([0; 65]);
    s(buf, "");
    n(buf, 0);
    n(buf, u32::MAX);
    s(buf, if tag.is_some() { kind } else { "同名" });
    n(buf, if tag.is_some() { u32::MAX } else { 1 });
    buf.extend([0; 25]);
    buf.extend([0, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0]);
    n(buf, 2);
    for (key, val) in [("miner", 0.), ("smith", 13.125)] {
        f(buf, val);
        f(buf, 9.);
        s(buf, key);
    }
    f(buf, 1.);
    buf.extend([0; 24]);
    n(buf, 0x7fff_ffff);
    buf.extend([0; 8]);
    buf.extend([0, 255, 255, 255, 255, 0]);
    s(buf, kind);
    n(buf, 5);
    let xy = buf.len();
    f(buf, 125.);
    f(buf, 145.);
    buf.extend([0; 32]);
    s(buf, kind);
    buf.extend([0; 2]);
    n(buf, if tag.is_some() { 2 } else { 1 });
    s(buf, "dwarf");
    if let Some(id) = tag {
        s(buf, id);
    }
    for a in [95., 115., 155., 175., 0.5, 0.5] {
        f(buf, a);
    }
    let number = buf.len();
    n(buf, serial);
    n(buf, u32::MAX);
    for a in [125., 145., 0., 1., 1.] {
        f(buf, a);
    }
    buf.push(0);
    n(buf, u32::from(tag.is_none()));
    let behaviour = buf.len();
    if tag.is_none() {
        n(buf, 0);
        buf.push(1);
        s(buf, "LycanthropyBehaviour");
        close(buf, behaviour);
    }
    buf.extend([1, 1, 0]);
    n(buf, 41);
    let tail = buf.len();
    n(buf, 0);
    close(buf, tail);
    [slots, xy, number, behaviour, tail]
}
#[test]
fn only_matching_hero_name_and_transform_tags_authorize_reading() {
    let read = |kind: &str, tag: Option<&str>| {
        let mut buf = Vec::new();
        typed_fixture(&mut buf, 1, kind, tag);
        let mut cursor = Cursor { data: &buf, pos: 0 };
        resident(&mut cursor, 10, 10, &mut Vec::new())
    };
    for &(id, _) in HERO_STATUES {
        let r = read(id, Some(id)).unwrap();
        assert_eq!(r.hero, Some(id));
        assert_eq!(
            r.female,
            matches!(id, "hero_priestess" | "hero_girl_nature")
        );
        assert!(r.editable().is_err());
        assert!(read(id, None).is_err());
        assert!(read(id, Some("hero_werewolf")).is_err());
    }
    assert!(read("worker", None).unwrap().editable().is_ok());
    assert!(read("hero_werewolf", Some("hero_werewolf")).is_err());
}

fn roster_fixture(recent: bool, count: u32) -> (Vec<u8>, Vec<[usize; 5]>) {
    let mut b = vec![];
    if recent {
        b.push(0);
    }
    n(&mut b, 1);
    n(&mut b, 0);
    n(&mut b, 1);
    for v in [1, 1, 3] {
        n(&mut b, v);
    }
    s(&mut b, "tree");
    n(&mut b, 2);
    if recent {
        b.extend([0; 5]);
    }
    for v in [0x7fff_ffff, 0, 0, 14, count] {
        n(&mut b, v);
    }
    let offsets = (0..count)
        .map(|i| resident_fixture(&mut b, i + 1, i == 1))
        .collect();
    b.push(0);
    for v in [1, 1, u32::MAX, 0, 0, 0, 0, 1, 0, 1] {
        n(&mut b, v);
    }
    let link = b.len();
    n(&mut b, 0);
    s(&mut b, "rat");
    b.extend([0; 22]);
    n(&mut b, 25);
    let end = b.len();
    n(&mut b, 0);
    close(&mut b, end);
    close(&mut b, link);
    (b, offsets)
}

#[test]
fn empty_distinct_from_invalid_and_same_names_are_separate() {
    for recent in [false, true] {
        let (b, _) = roster_fixture(recent, 0);
        assert!(table(&b, 0, 10, 10, recent).unwrap().is_empty());
        let (b, _) = roster_fixture(recent, 2);
        let rows = table(&b, 0, 10, 10, recent).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].custom_name, rows[1].custom_name);
        assert_ne!(rows[0].serial, rows[1].serial);
        assert_eq!(rows[1].carried, ["wood", "wood"]);
        assert_eq!(rows[0].skills[0].value, 0.0);
        assert_eq!(rows[1].skills[1].value, 13.125);
        assert_eq!(rows[1].equipment[0].1, "cap");
        assert_eq!(rows[1].equipment[1].1, "");
        assert_eq!((rows[0].col, rows[0].row), (2, 2));
        for end in 0..b.len() {
            assert!(table(&b[..end], 0, 10, 10, recent).is_err(), "{end}");
        }
    }
}
#[test]
fn bad_counts_duplicate_ids_links_transforms_and_skills_reject_whole_list() {
    let (b, offsets) = roster_fixture(true, 2);
    let [slots, xy, number, behaviour, tail] = offsets[1];
    for (at, bad) in [
        (slots, 7),
        (xy, 124f32.to_bits()),
        (number, 1),
        (behaviour, tail as u32),
        (tail, 0),
        (b.len() - 4, 0),
    ] {
        let mut bad_row = b.clone();
        bad_row[at..at + 4].copy_from_slice(&bad.to_le_bytes());
        assert!(table(&bad_row, 0, 10, 10, true).is_err());
    }
    let i = b.windows(5).position(|v| v == b"smith").unwrap();
    let mut repeated = b.clone();
    repeated[i..i + 5].copy_from_slice(b"Miner");
    assert!(table(&repeated, 0, 10, 10, true).is_err());
    let mut excessive = b.clone();
    excessive[i - 12..i - 8].copy_from_slice(&f32::NAN.to_le_bytes());
    assert!(table(&excessive, 0, 10, 10, true).is_err());
}
