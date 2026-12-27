use super::*;
fn put(buf: &mut [u8], i: usize, v: u32) {
    buf[i..i + 4].copy_from_slice(&v.to_le_bytes());
}
fn add(buf: &mut Vec<u8>, s: &[u8]) {
    buf.extend_from_slice(&((s.len() + 1) as u32).to_le_bytes());
    buf.extend_from_slice(s);
    buf.push(0);
}
fn sample(keys: &[&str]) -> Vec<u8> {
    let mut raw = vec![0; 112];
    put(&mut raw, 0, MAGICS[1]);
    put(&mut raw, 4, 1);
    put(&mut raw, 20, 11);
    raw[24..35].copy_from_slice(b"GameObject\0");
    put(&mut raw, 99, 1);
    raw[107] = 1;
    put(&mut raw, 108, 11);
    raw.extend_from_slice(b"Blackboard\0");
    add(&mut raw, b"");
    add(&mut raw, b"");
    raw.extend_from_slice(&[0; 8]);
    raw.extend_from_slice(&(keys.len() as u32).to_le_bytes());
    for (i, name) in keys.iter().enumerate() {
        add(&mut raw, name.as_bytes());
        raw.push(i as u8);
        raw.extend_from_slice(&[0; 16]);
        add(&mut raw, b"");
    }
    let end = raw.len() as u32;
    put(&mut raw, 16, end + 20);
    put(&mut raw, 103, end);
    raw.extend_from_slice(&[1, 1, 0, 1, 0, 0, 0]);
    raw.extend_from_slice(&(end + 20).to_le_bytes());
    raw.extend_from_slice(&[0; 9]);
    raw
}

#[test]
fn distinguish_unassigned_off_zero_and_absent() {
    let data = sample(&["unset", "off", "int", "float", "other"]);
    let s = parse(&data).unwrap();
    assert_eq!(s["unset"], Field::Unset);
    assert_eq!(s["off"], Field::Boolean(false));
    assert_eq!(s["int"], Field::Integer(0));
    assert_eq!(s["float"], Field::Float(0.0));
    assert_eq!(s["other"], Field::Unsupported(4));
    assert!(!s.contains_key("absent"));
    assert_eq!(decode(0, &[255; 16]), Ok(Field::Unset));
    assert!(decode(1, &[2; 16]).is_err());
    assert!(decode(3, &[255; 16]).is_err());
    assert!(decode(2, &[0; 15]).is_err());
}
#[test]
fn rejects_ambiguous_or_incomplete_component_and_parent() {
    let mut data = sample(&["x"]);
    for size in 0..data.len() {
        assert!(parse(&data[..size]).is_err())
    }
    assert!(parse(&sample(&["x", "x"])).is_err());
    assert!(parse(&sample(&[""])).is_err());
    for i in [
        0,
        4,
        16,
        24,
        99,
        103,
        107,
        108,
        112,
        data.len() - 19,
        data.len() - 13,
        data.len() - 1,
    ] {
        let mut bad = data.clone();
        bad[i] ^= 8;
        assert!(parse(&bad).is_err(), "accepted {i}");
    }
    data.extend_from_slice(b"Blackboard\0");
    assert!(parse(&data).is_err());
}
#[test]
fn changes_keep_type_missing_and_unknown_distinct() {
    use Field::*;
    let old = Fields::from([
        ("a".into(), Unset),
        ("b".into(), Boolean(false)),
        ("c".into(), Integer(0)),
        ("d".into(), Float(0.0)),
        ("e".into(), Unsupported(4)),
        ("g".into(), Unsupported(11)),
    ]);
    let mut new = old.clone();
    new.remove("a");
    new.insert("b".into(), Unset);
    new.insert("c".into(), Boolean(false));
    new.insert("d".into(), Integer(0));
    new.insert("f".into(), Integer(-1));
    new.insert("g".into(), Unsupported(8));
    let diff = compare(&old, &new);
    assert_eq!(
        (diff.before, diff.after, diff.changes.len(), diff.unresolved),
        (6, 6, 6, 1)
    );
    let re = compare(&new, &old);
    let mut rebuilt = old.clone();
    for (item, other) in diff.changes.iter().zip(&re.changes) {
        assert_eq!(item.key, other.key);
        assert_eq!(item.before, other.after);
        assert_eq!(item.after, other.before);
        assert_eq!(rebuilt.remove(&item.key), item.before);
        if let Some(value) = &item.after {
            rebuilt.insert(item.key.clone(), value.clone());
        }
    }
    assert_eq!(rebuilt, new);
    assert!(compare(&old, &old).changes.is_empty());
    assert_eq!(compare(&old, &old).unresolved, 2);
}

#[test]
fn compares_supported_revisions_but_rejects_mixed_worlds_or_bad_input() {
    let old = sample(&["a", "b"]);
    let mut new = sample(&["a", "c"]);
    put(&mut new, 0, MAGICS[0]);
    let diff = compare_files(&old, &new).unwrap();
    assert_eq!(diff.changes.len(), 2);
    assert_eq!(diff.changes[0].key, "b");
    assert_eq!(diff.changes[1].key, "c");
    put(&mut new, 4, 2);
    assert!(compare_files(&old, &new).unwrap_err().contains("世界编号"));
    assert!(compare_files(&old, &new[..10])
        .unwrap_err()
        .contains("对照文件"));
    assert!(compare_files(&[], &new).unwrap_err().contains("原文件"));
}

#[test]
fn check_all_configured_boards() {
    let Ok(files) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut distinct = std::collections::BTreeSet::new();
    let mut summary = [0usize; 4];
    let mut pairs = [0usize; 3];
    for name in files.split('|') {
        let bytes = std::fs::read(name).unwrap();
        let fields = parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        if let Some(main) = name
            .strip_suffix(".bak")
            .filter(|main| files.split('|').any(|p| p == *main))
        {
            let selected = std::fs::read(main).unwrap();
            let delta = compare_files(&bytes, &selected).unwrap();
            let reversed = compare_files(&selected, &bytes).unwrap();
            assert_eq!(
                (delta.before, delta.after),
                (reversed.after, reversed.before)
            );
            assert_eq!(delta.changes.len(), reversed.changes.len());
            assert_eq!(delta.unresolved, reversed.unresolved);
            for (a, b) in delta.changes.iter().zip(&reversed.changes) {
                assert_eq!(a.key, b.key);
                assert_eq!(a.before, b.after);
                assert_eq!(a.after, b.before);
            }
            pairs[0] += 1;
            pairs[1] += delta.changes.len();
            pairs[2] += delta.unresolved;
        }
        summary[0] += 1;
        for (id, value) in fields {
            distinct.insert(id);
            summary[1] += 1;
            summary[2] += usize::from(value == Field::Unset);
            summary[3] += usize::from(matches!(value, Field::Unsupported(_)));
        }
    }
    println!(
        "world fields: files={} records={} unset={} unsupported={} keys={}",
        summary[0],
        summary[1],
        summary[2],
        summary[3],
        distinct.len()
    );
    println!("world events: backup pairs, changes, unresolved {pairs:?}");
    assert!(summary[0] > 0 && summary[1] > 0);
}
