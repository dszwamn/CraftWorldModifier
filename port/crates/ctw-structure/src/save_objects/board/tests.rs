use super::*;

fn fixture(tag: u8) -> Vec<u8> {
    let mut b = vec![0; 4];
    b.extend_from_slice(HEADER);
    b.extend_from_slice(&[1, 0, 0, 0, 0, 1, 0, 0, 0, 0]);
    b.extend_from_slice(&[0; 8]);
    b.extend_from_slice(&3u32.to_le_bytes());
    for (name, t, value) in [
        ("has_pandora_chest", 1, 0),
        ("has_pandora_event", 1, 1),
        ("additional_dwarfs", tag, 3),
    ] {
        b.extend_from_slice(&(name.len() as u32 + 1).to_le_bytes());
        b.extend_from_slice(name.as_bytes());
        b.extend_from_slice(&[0, t]);
        b.extend_from_slice(&u32::to_le_bytes(value));
        b.extend_from_slice(&[0xab; 12]);
        b.extend_from_slice(&[1, 0, 0, 0, 0]);
    }
    let end = b.len() as u32;
    b[..4].copy_from_slice(&end.to_le_bytes());
    b
}

#[test]
fn only_linked_typed_cells_are_values() {
    let mut b = fixture(2);
    let board = read(&b, &[0]).unwrap();
    assert_eq!(board.chest, Some(false));
    assert_eq!(board.event, Some(true));
    assert_eq!(board.extra.unwrap().1, 3);
    assert!(read(&b, &[]).is_err());
    assert!(read(&b, &[0, 0]).is_err());
    for tag in [0, 1, 3] {
        assert_eq!(read(&fixture(tag), &[0]).unwrap().extra, None);
    }
    let at = board.extra.unwrap().0;
    b[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(read(&b, &[0]).unwrap().extra, None);
    let mut invalid = fixture(2);
    let key = invalid
        .windows(18)
        .position(|v| v == b"has_pandora_event\0")
        .unwrap();
    invalid[key + 19] = 7;
    assert_eq!(read(&invalid, &[0]).unwrap().event, None);
    invalid[key..key + 18].copy_from_slice(b"has_pandora_chest\0");
    assert!(read(&invalid, &[0]).is_err());
    for i in [0, 4, 20, 38, at - 1, at + 16] {
        let mut wrong = fixture(2);
        wrong[i] = 0xff;
        assert!(read(&wrong, &[0]).is_err());
    }
    for n in 0..b.len() {
        assert!(read(&b[..n], &[0]).is_err());
    }
}

#[test]
fn configured_flags_and_existing_integer_roundtrip() {
    let Ok(files) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut stats = [0; 7];
    for path in files.split('|').filter(|s| !s.is_empty()) {
        let bytes = std::fs::read(path).unwrap();
        let w = globals::read_clock_and_mana(&bytes).unwrap();
        let state = crate::save_objects::pandora::observe(&bytes).unwrap();
        assert_eq!(state.chest_flag, Some(!state.chests.is_empty()), "{path}");
        stats[0] += 1;
        stats[1] += usize::from(state.chest_flag == Some(true));
        stats[2] += usize::from(state.event_flag == Some(true));
        let Ok(v) = w.additional_dwarfs() else {
            assert!(w.copy_with_additional_dwarfs(&bytes, 1).is_err());
            stats[3] += 1;
            continue;
        };
        stats[4] += usize::from(v == 0);
        stats[5] += usize::from(v == 1);
        let target = if v == 3 { 2 } else { 3 };
        let changed = w.copy_with_additional_dwarfs(&bytes, target).unwrap();
        let at = w.board.as_ref().unwrap().extra.unwrap().0;
        assert_eq!(&changed[..at], &bytes[..at]);
        assert_eq!(&changed[at + 4..], &bytes[at + 4..]);
        let check = globals::read_clock_and_mana(&changed).unwrap();
        assert_eq!(check.additional_dwarfs(), Ok(target));
        assert!(w.copy_with_additional_dwarfs(&changed, v).is_err());
        assert!(w.copy_with_additional_dwarfs(&bytes, 9999).is_err());
        assert_eq!(
            check.copy_with_additional_dwarfs(&changed, v).unwrap(),
            bytes
        );
        stats[6] += 1;
    }
    eprintln!("states files / chests / events / extra-untyped / zero / one / reversed {stats:?}");
    assert!(stats[0] > 0);
    if std::env::var_os("CTW_REQUIRE_LOADED_PACK").is_some() {
        assert!(stats[2] > 0 && stats[3] > 0 && stats[4] > 0 && stats[5] > 0);
    }
}
