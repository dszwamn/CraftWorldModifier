use super::*;
use std::collections::BTreeMap;
fn encoded(b: &mut Vec<u8>, s: &str) {
    b.extend(((s.len() + 1) as u32).to_le_bytes());
    b.extend(s.as_bytes());
    b.push(0);
}

fn fixture(days: &[u32]) -> Vec<u8> {
    let mut b = vec![0; 4];
    b.extend(HEADER);
    encoded(&mut b, "Chronicles.xml");
    encoded(&mut b, "");
    b.extend([0; 8]);
    b.extend((days.len() as u32).to_le_bytes());
    for day in days {
        encoded(&mut b, "monster_wave_good");
        encoded(&mut b, "chronicle_monster_wave_good");
        encoded(&mut b, "chronicle_monster_wave_good_desc");
        for i in [*day, 0, 1, u32::MAX, 0] {
            b.extend(i.to_le_bytes());
        }
        encoded(&mut b, "gfx\\ui\\icons\\events\\monster_wave");
    }
    b.extend([1, 0, 1, 1, 0, 0, 0, 0]);
    let n = b.len() as u32;
    b[..4].copy_from_slice(&n.to_le_bytes());
    b
}

#[test]
fn typed_boundary_and_order() {
    let b = fixture(&[1, 1, 5]);
    let log = parse(&b, &[0], 8).unwrap();
    assert_eq!(log.rows.len(), 3);
    assert_eq!(log.rows[0], log.rows[1]);
    assert!(parse(&b, &[], 8).is_err());
    assert!(parse(&b, &[0, 0], 8).is_err());
    assert!(parse(&b, &[0], 4).is_err());
    assert!(parse(&fixture(&[2, 1]), &[0], 4).is_err());
    assert!(parse(&fixture(&[]), &[0], 1).unwrap().rows.is_empty());
    for i in 0..b.len() {
        assert!(parse(&b[..i], &[0], 8).is_err());
    }
    let event = 4 + HEADER.len() + 36;
    for at in [
        0,
        4,
        event - 4,
        event + 4,
        event + 32,
        b.len() - 1,
        b.len() - 8,
    ] {
        let mut bad = b.clone();
        bad[at] ^= 254;
        assert!(parse(&bad, &[0], 8).is_err(), "altered byte {at}");
    }
}

#[test]
fn exact_prefix_required_for_additions() {
    let now = parse(&fixture(&[1, 1, 4]), &[0], 5).unwrap();
    let previous = parse(&fixture(&[1, 1]), &[0], 2).unwrap();
    assert_eq!(now.common_prefix(&previous), 2);
    assert_eq!(now.appended_since(&previous), &now.rows[2..]);
    assert!(previous.appended_since(&now).is_empty());
    assert!(now
        .appended_since(&parse(&fixture(&[]), &[0], 1).unwrap())
        .is_empty());
    assert!(now
        .appended_since(&parse(&fixture(&[1]), &[0], 6).unwrap())
        .is_empty());
    let mut other = previous.clone();
    other.rows[1].icon.push('x');
    assert_eq!(now.common_prefix(&other), 1);
    assert!(now.appended_since(&other).is_empty());
    assert!(serde_json::to_value(&now).unwrap()["rows"][0]
        .get("icon")
        .is_none());
}

#[test]
fn configured_world_chronicles_and_resident_names() {
    let Ok(files) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 12];
    let mut ids = BTreeMap::new();
    for path in files.split('|').filter(|s| !s.is_empty()) {
        let raw = std::fs::read(path).unwrap();
        let history = inspect(&raw).unwrap_or_else(|e| panic!("{path}: {e}"));
        let people = crate::save_objects::residents::decode(&raw).unwrap();
        totals[0] += 1;
        totals[1] += history.rows.len();
        totals[2] = totals[2].max(history.rows.len());
        let mut names = BTreeMap::new();
        for e in &history.rows {
            *ids.entry(e.id.clone()).or_insert(0) += 1;
            if !e.standard {
                totals[3] += 1;
                continue;
            }
            match e.id.as_str() {
                "monster_wave_good" => totals[4] += 1,
                "monster_wave_bad" => totals[5] += 1,
                "dwarf_new" | "dwarf_die" => {
                    let new = e.id == "dwarf_new";
                    totals[if new { 6 } else { 7 }] += 1;
                    *names
                        .entry((e.name_index.unwrap(), e.female.unwrap()))
                        .or_insert(0i32) += if new { 1 } else { -1 };
                }
                _ => (),
            }
        }
        let mut roster = BTreeMap::new();
        for r in &people {
            *roster.entry((r.name_index, r.female)).or_insert(0i32) += 1;
            if r.serial == 317715 {
                eprintln!(
                    "arrival #{} index={} female={} last={:?}",
                    r.serial,
                    r.name_index,
                    r.female,
                    history.rows.last()
                );
            }
        }
        names.retain(|_, n| *n != 0);
        totals[8] += usize::from(names == roster);
        totals[9] += people.len();
        totals[10] += usize::from(raw[4] == 2);
        totals[11] += usize::from(raw[0] == 0x76);
    }
    eprintln!("log files/rows/max/other/good/bad/new/dead/equal-rosters/people/secondary/recent {totals:?} kinds={}",ids.len());
    assert!(totals[0] > 0);
}
