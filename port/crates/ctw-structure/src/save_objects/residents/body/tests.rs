use super::*;
use crate::save_objects::read_clock_and_mana;
use std::fs;

#[test]
fn configured_saved_bodies_clock_and_mana() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 6];
    for p in paths.split('|').filter(|s| s.ends_with(".sav")) {
        let data = fs::read(p).unwrap();
        let clock = read_clock_and_mana(&data).unwrap_or_else(|e| panic!("{p}: {e}"));
        let target = if clock.current == clock.maximum {
            clock.maximum / 2.
        } else {
            clock.maximum
        };
        let seconds = if clock.elapsed < 300.0 { 360. } else { 0. };
        let copy = clock.copy_with(&data, target, seconds, 620.).unwrap();
        let check = read_clock_and_mana(&copy).unwrap();
        assert_eq!(check.day, clock.day);
        assert_eq!(check.maximum, clock.maximum);
        assert_eq!(check.current, target);
        assert_eq!(check.elapsed, seconds);
        assert!(
            check
                .copy_with(&copy, clock.current, clock.elapsed, 620.)
                .unwrap()
                == data
        );
        assert!(clock.copy_with(&copy, 0., seconds, 620.).is_err());
        assert!(clock.copy_with(&data, target, 620., 620.).is_err());
        assert!(clock
            .copy_with(&data, clock.maximum + 1., 0., 620.)
            .is_err());
        let roster = decode(&data).unwrap();
        let mut fields = BTreeMap::new();
        let mut undo = BTreeMap::new();
        for person in &roster {
            let c = person.condition();
            let (hp, limit, food) = (c.hp.unwrap(), c.max_hp.unwrap(), c.satiety.unwrap());
            totals[2] += usize::from(hp < limit);
            totals[3] += usize::from(hp > limit);
            totals[4] += usize::from(food < 10.);
            totals[5] += usize::from(c.can_move);
            if hp < limit {
                fields.insert(
                    person.serial,
                    Targets {
                        hp: Some(limit),
                        ..Targets::default()
                    },
                );
                undo.insert(
                    person.serial,
                    Targets {
                        hp: Some(hp),
                        ..Targets::default()
                    },
                );
            }
        }
        if !fields.is_empty() {
            let saved = body_copy(&data, &fields).unwrap();
            for (p, after) in roster.iter().zip(decode(&saved).unwrap()) {
                let mut expected = p.condition();
                if fields.contains_key(&p.serial) {
                    expected.hp = expected.max_hp;
                }
                assert_eq!(expected, after.condition());
            }
            assert!(body_copy(&saved, &undo).unwrap() == data);
        }
        if let Some(p) = roster.iter().find(|p| p.condition().can_move) {
            let c = p.condition();
            let pos = if c.x > 90.0 { c.x - 60. } else { c.x + 60. };
            let change = |x, satiety| {
                BTreeMap::from([(
                    p.serial,
                    Targets {
                        x: Some(x),
                        satiety: Some(satiety),
                        ..Default::default()
                    },
                )])
            };
            let saved = body_copy(&data, &change(pos, 10.)).unwrap();
            assert!(body_copy(&saved, &change(c.x, c.satiety.unwrap())).unwrap() == data);
            assert!(body_copy(&data, &change(-1., 10.)).is_err());
            assert!(body_copy(&data, &change(pos, 11.)).is_err());
            let mut bad = data.clone();
            bad[p.body.action + 88] = 9;
            assert!(body_copy(&bad, &change(pos, 10.)).is_err());
        }
        totals[0] += 1;
        totals[1] += roster.len();
    }
    eprintln!("worlds/residents/injured/above cap/hungry/aligned {totals:?}");
    assert!(totals[0] > 0 && totals[1] > 0);
}
