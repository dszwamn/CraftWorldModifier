use super::*;
use std::collections::BTreeSet;

fn batch() -> Batch {
    Batch {
        id: "dragon_egg".into(),
        col: 3,
        row: 1,
        count: 5,
        spacing: 2,
    }
}
#[test]
fn catalog_singletons_edge_and_bad_batches() {
    let all = catalog();
    assert_eq!(all.len(), 57);
    assert_eq!(
        all.iter()
            .map(|t| t["id"].as_str().unwrap())
            .collect::<BTreeSet<_>>()
            .len(),
        57
    );
    for t in &all {
        let b = Batch {
            id: t["id"].as_str().unwrap().into(),
            ..batch()
        };
        assert_eq!(b.points().is_err(), t["single"] == true);
        assert_eq!(Batch { count: 1, ..b }.points().unwrap().len(), 1);
    }
    for b in [
        Batch {
            count: 17,
            ..batch()
        },
        Batch {
            count: 0,
            ..batch()
        },
        Batch {
            spacing: 0,
            ..batch()
        },
        Batch {
            spacing: 13,
            ..batch()
        },
        Batch {
            id: "bad".into(),
            ..batch()
        },
        Batch {
            row: i32::MAX,
            ..batch()
        },
    ] {
        assert!(b.points().is_err());
    }
    let pts = batch().points().unwrap();
    assert_eq!(
        pts.iter().map(|p| (p.col, p.row)).collect::<Vec<_>>(),
        vec![(3, 1), (5, 1), (7, 1), (3, 3), (5, 3)]
    );
}
#[test]
fn mixed_template_positions_have_individual_reasons_and_a_separate_rollback() {
    let Ok(files) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let mut totals = [0usize; 5];
    for f in files.split('|').filter(|s| s.ends_with(".sav")) {
        let raw = std::fs::read(f).unwrap();
        let (grid, table) = save_objects::decode(&raw).unwrap();
        let Some(o) = table
            .objects
            .iter()
            .find(|o| o.anchor().is_some() && allowed(&o.id) && !single(&o.id))
        else {
            continue;
        };
        let free = (0..grid.tiles.len())
            .map(|i| ((i % grid.width) as i32, (i / grid.width) as i32))
            .filter(|&(x, y)| !table.objects.iter().any(|v| v.col == x && v.row == y))
            .take(4)
            .collect::<Vec<_>>();
        let p = |id: &str, xy: (i32, i32)| json!({"id":id,"col":xy.0,"row":xy.1});
        let pts = json!([
            p(&o.id, free[0]),
            p(&o.id, free[1]),
            p(&o.id, (o.col, o.row)),
            p(&o.id, free[2]),
            p("portal", free[2]),
            p("bad", free[3]),
            p(&o.id, (grid.width as i32, 0))
        ]);
        let plan = template(&raw, &table, grid.width, grid.height, &pts).unwrap();
        assert_eq!(plan["verified"], true, "{plan}");
        assert_eq!(plan["inserted"], 2);
        assert_eq!(plan["skipped"], 5);
        assert_eq!(plan["rows"][2]["reason"], "已有对象");
        assert_eq!(plan["rows"][3]["reason"], "同批重合");
        assert_eq!(plan["rows"][4]["reason"], "同批重合");
        assert_eq!(plan["rows"][5]["reason"], "目录外");
        assert_eq!(plan["rows"][6]["reason"], "越界");
        assert_eq!(plan["proof"]["restored_sha256"], digest(&raw));
        let b = Batch {
            id: o.id.clone(),
            col: grid.width as i32 - 1,
            row: grid.height as i32 - 1,
            count: 4,
            spacing: 1,
        };
        let edge = project(&raw, &table, grid.width, grid.height, &b.points().unwrap()).unwrap();
        assert_eq!(
            edge["rows"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|r| r["reason"] == "越界")
                .count(),
            3
        );
        assert_eq!(std::fs::read(f).unwrap(), raw);
        for (i, n) in [1, 2, 5, table.objects.len(), grid.tiles.len()]
            .into_iter()
            .enumerate()
        {
            totals[i] += n;
        }
    }
    assert!(totals[0] > 0);
    eprintln!("mixed layout worlds/added/skipped/retained/tiles {totals:?}");
}
