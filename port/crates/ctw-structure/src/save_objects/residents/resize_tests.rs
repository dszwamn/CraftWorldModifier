use super::*;

#[test]
fn configured_variable_gear_for_one_or_many_residents_relocates_and_reverses() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0; 6];
    for path in paths.split('|').filter(|s| !s.is_empty()) {
        let raw = std::fs::read(path).unwrap();
        let mut expected = decode(&raw).unwrap();
        if expected.is_empty() {
            continue;
        }
        for (i, r) in expected.iter_mut().enumerate() {
            let index = (0..8).find(|&i| !r.reserved_slot(SLOT_KEYS[i])).unwrap();
            let before = r.equipment[index].1.clone();
            let after = if before.is_empty() || i % 2 == 0 {
                "test_item_for_resize"
            } else {
                ""
            };
            if i == 0 {
                let bytes =
                    equipment_copy(&raw, r.serial, &[(SLOT_KEYS[index], &before, after)]).unwrap();
                assert_eq!(bytes.len() + before.len(), raw.len() + after.len());
                assert!(
                    equipment_copy(&bytes, r.serial, &[(SLOT_KEYS[index], after, &before)])
                        .unwrap()
                        == raw
                );
            }
            totals[1] += 1;
            totals[2] += usize::from(before.len() < after.len());
            totals[3] += usize::from(before.len() > after.len());
            r.equipment[index].1 = after.into();
            if let Some(skill) = r.skills.first_mut() {
                skill.value = if skill.value == 2. { 13. } else { 2. };
                totals[4] += 1;
            }
        }
        let patch = RosterPatch::between(&raw, &expected).unwrap();
        let copy = patch.apply(&raw).unwrap();
        assert_eq!(decode(&copy).unwrap(), expected);
        assert!(patch.revert(&copy).unwrap() == raw);
        assert_eq!(
            crate::quest_log::parse(&copy).unwrap(),
            crate::quest_log::parse(&raw).unwrap()
        );
        assert_eq!(
            crate::save_objects::decode(&copy).unwrap(),
            crate::save_objects::decode(&raw).unwrap()
        );
        let mut conflict = raw.clone();
        conflict[expected[0].equipment_span.start] ^= 1;
        assert!(patch.apply(&conflict).is_err());
        let mut bad = copy;
        bad[expected[0].equipment_span.start] ^= 1;
        assert!(patch.revert(&bad).is_err());
        totals[5] += usize::from(raw[4..8] == 2u32.to_le_bytes());
        totals[0] += 1;
    }
    eprintln!("resize files/residents/longer/shorter/skills/secondary {totals:?}");
    assert!(totals[0] > 0);
}
