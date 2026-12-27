use super::*;
use crate::{save_map::paths, save_structures::generation::added::tests::selected};

fn point(id: u32, x: i32, y: i32, protection: Option<&'static str>) -> Drop {
    Drop {
        serial: id,
        marker: id as u64 + 4,
        id: "stone".into(),
        col: x,
        row: y,
        protection,
    }
}

#[test]
fn scope_is_explicit_and_checks_the_inclusive_circle() {
    let data = Census {
        width: 80,
        height: 100,
        rows: vec![
            point(11, 10, 12, None),
            point(10, 13, 16, None),
            point(12, 14, 16, None),
            point(13, 13, 16, Some("保留")),
            point(14, i32::MIN, i32::MIN, Some("图外")),
        ],
        stock: BTreeMap::from([("stone".into(), 8)]),
    };
    let circle = Scope::Circle {
        col: 10,
        row: 12,
        radius: 5,
    };
    assert_eq!(circle.select(&data).unwrap(), (vec![10, 11], 1));
    assert_eq!(
        Scope::World {}.select(&data).unwrap(),
        (vec![10, 11, 12], 2)
    );
    for serials in [
        vec![],
        vec![0],
        vec![10, 10],
        vec![11, 10],
        vec![10, 13],
        vec![19],
    ] {
        assert!(Scope::Picked { serials }.select(&data).is_err());
    }
    for (col, row, radius) in [
        (80, 0, 5),
        (0, 100, 5),
        (10, 12, 0),
        (10, 12, 513),
        (70, 77, 1),
    ] {
        assert!(Scope::Circle { col, row, radius }.select(&data).is_err());
    }
    for value in [
        json!({"kind":"world","serials":[]}),
        json!({"kind":"picked"}),
        json!({"kind":"auto"}),
    ] {
        assert!(serde_json::from_value::<Scope>(value).is_err());
    }
}

#[test]
fn configured_drops_inventory_comparison_and_recovery() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let mut coverage = [false; 4];
    let mut observed = [0; 4];
    let mut largest = 0;
    for path in paths(&roots) {
        let source = Source::selected(&selected(&path));
        let raw = source.read(&roots).unwrap();
        let frame = Frame::read(&raw).unwrap();
        let n = frame.drops.rows.len();
        observed[0] += 1;
        observed[1] += n;
        largest = largest.max(n);
        if let Ok(change) = source.with_adjacent(&roots, adjacent) {
            assert_eq!(change["current"], n);
            assert_eq!(change["source_sha256"], source.sha256());
            observed[2] += 1;
            observed[3] += change["items"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|row| row["previous"] != row["current"])
                .count();
        }
        let Some(row) = frame.drops.rows.iter().find(|r| r.protection.is_none()) else {
            continue;
        };
        let which = if save_tables::secondary(&raw) {
            1
        } else if n > 3000 {
            2
        } else if raw[..4] == 0x276u32.to_le_bytes() {
            3
        } else {
            0
        };
        if coverage[which] {
            continue;
        }
        coverage[which] = true;
        let picked = Scope::Picked {
            serials: vec![row.serial],
        };
        let scope = match which {
            1 | 2 => Scope::World {},
            3 => Scope::Circle {
                col: row.col as u32,
                row: row.row as u32,
                radius: 5,
            },
            _ => picked.clone(),
        };
        let result = Review::build(source.file(), &raw, &frame, scope.clone()).unwrap();
        let p = &result.project;
        assert_eq!(p.kept + p.serials.len(), n);
        assert_eq!(
            p.source_bytes - p.copy_bytes,
            drops::RECORD_SIZE * p.serials.len()
        );
        assert_eq!(
            p.stock.iter().map(|e| e.amount as usize).sum::<usize>(),
            p.serials.len()
        );
        eprintln!(
            "sample={which} {} before={n} selected={} kept={} types={} protected={} quests={}",
            p.file,
            p.serials.len(),
            p.kept,
            p.stock.len(),
            p.protected,
            p.quests
        );
        if which != 0 && which != 2 {
            continue;
        }
        let tmp = tempfile::tempdir().unwrap();
        let output = tmp.path().join("collection_copies");
        assert!(archive::publish(&roots, &output, &source, picked.clone(), "outdated").is_err());
        assert!(!output.exists());
        let done = archive::publish(&roots, &output, &source, scope, &result.revision).unwrap();
        let manifest = Path::new(done["project_path"].as_str().unwrap());
        let folder = manifest.parent().unwrap();
        let copy = Path::new(done["save_path"].as_str().unwrap());
        let original = Path::new(done["original_path"].as_str().unwrap());
        assert_eq!(fs::read(original).unwrap(), raw);
        assert_eq!(fs::read(copy).unwrap(), result.copy);
        assert_eq!(source.read(&roots).unwrap(), raw);
        let stored = fs::read(manifest).unwrap();
        let opened = archive::reopen(folder).unwrap();
        assert_eq!(opened["project"], done["project"]);
        assert_eq!(opened["revision"], done["revision"]);
        assert_eq!(opened["data"]["rows"].as_array().unwrap().len(), n);
        if which == 0 {
            let mut wrong = opened["project"].clone();
            wrong["file"] = json!("../game1.sav");
            fs::write(manifest, serde_json::to_vec(&wrong).unwrap()).unwrap();
            assert!(archive::reopen(folder).is_err());
            let mut wrong = opened["project"].clone();
            wrong["stock"][0]["after"] = json!(1_500_000_000);
            fs::write(manifest, serde_json::to_vec(&wrong).unwrap()).unwrap();
            assert!(archive::reopen(folder).is_err());
            fs::write(manifest, stored).unwrap();
            fs::write(copy, &raw).unwrap();
            assert!(archive::reopen(folder).is_err());
            fs::write(copy, &result.copy).unwrap();
            fs::write(original, &result.copy).unwrap();
            assert!(archive::reopen(folder).is_err());
            fs::write(original, &raw).unwrap();
            fs::write(folder.join("extra"), b"unexpected").unwrap();
            assert!(archive::reopen(folder).is_err());
        }
    }
    assert!(coverage.iter().any(|v| *v));
    eprintln!("worlds/records/backup pairs/type deltas {observed:?} largest={largest}, main/second/large/recent {coverage:?}");
}
