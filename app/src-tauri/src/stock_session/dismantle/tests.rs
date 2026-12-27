use super::*;

fn sel() -> Selection {
    Selection {
        name_en: "ladder".into(),
        slot: "0x1250".into(),
        before: 11,
    }
}
#[test]
fn quantity_slot_and_identity_must_be_unique() {
    let pick = sel();
    assert!(validate(std::slice::from_ref(&pick)).is_ok());
    for slot in ["", "0x0", "0x+20", "0xff/0", "0x111111111"] {
        assert!(validate(&[Selection {
            slot: slot.into(),
            ..sel()
        }])
        .is_err());
    }
    assert!(validate(&[
        pick.clone(),
        Selection {
            name_en: "wood".into(),
            ..sel()
        }
    ])
    .is_err());
    assert!(validate(&[
        pick,
        Selection {
            name_en: "LADDER".into(),
            slot: "0xAE1".into(),
            ..sel()
        }
    ])
    .is_err());
    assert!(validate(&[Selection {
        before: -1,
        ..sel()
    }])
    .is_err());
    assert!(validate(&[]).is_err());
}
#[test]
fn full_grid_loss_is_subtracted_after_division() {
    for output in 1..=17 {
        for n in 1..=9 {
            let expected =
                (n / output) as i32 - (((n as f32 * 30. / 100.) + 0.5).floor() as i32).max(1);
            assert_eq!(
                model::returned(n, output),
                (expected >= 1).then_some(expected as u32)
            );
        }
    }
    assert_eq!(model::returned(5, 1), Some(3)); // old boot
    assert_eq!(model::returned(2, 4), None); // torches
    assert_eq!(model::returned(3, 15), None); // rails
    assert_eq!(model::returned(9, 2), Some(1));
    assert_eq!(model::returned(9, 0), None);
    assert_eq!(model::returned(10, 1), None);
    assert_eq!(model::limits(5, 3, 3), (1, 3));
    assert_eq!(model::limits(3, 3, 2), (2, 2));
}
fn receipt(before: u32, done: u32, cause: u32, changes: &[u32]) -> Vec<u8> {
    let mut output = vec![0u8; 16 + 9 * 8];
    for (i, n) in [before, before - done, done, cause].into_iter().enumerate() {
        output[i * 4..i * 4 + 4].copy_from_slice(&n.to_le_bytes());
    }
    for (i, n) in changes.iter().enumerate() {
        output[16 + i * 8..20 + i * 8].copy_from_slice(&5u32.to_le_bytes());
        output[20 + i * 8..24 + i * 8].copy_from_slice(&(5 + n).to_le_bytes());
    }
    output
}
fn mixed() -> Recipe {
    Recipe {
        id: 9,
        address: 12,
        start: 24,
        count: 1,
        grid: vec![(3, 1), (3, 4), (2, 5)],
        per_item: 2,
        materials: vec![
            model::Material {
                id: 2,
                name_en: "stone".into(),
                min: 0,
                max: 1,
                limit: 999,
            },
            model::Material {
                id: 3,
                name_en: "wood".into(),
                min: 1,
                max: 2,
                limit: 999,
            },
        ],
        revision: "r".into(),
        safe_count: 8,
    }
}
#[test]
fn a_receipt_must_balance_both_sides_even_when_partial() {
    let check = |raw: &[u8]| native::verify(raw, 8, 4, &mixed());
    let raw = receipt(8, 4, 0, &[2, 6]);
    let result = check(&raw).unwrap();
    assert_eq!(result["status"], "applied");
    assert_eq!(result["returned"][0]["before"], 5);
    assert_eq!(result["returned"][1]["after"], 11);
    let part = check(&receipt(8, 2, 4, &[2, 2])).unwrap();
    assert_eq!(
        (part["processed"].as_u64(), part["after"].as_u64()),
        (Some(2), Some(6))
    );
    assert_eq!(part["status"], "stopped");
    for bad in [
        receipt(8, 4, 0, &[5, 3]),
        receipt(8, 4, 0, &[0, 7]),
        receipt(8, 3, 0, &[3, 3]),
        receipt(8, 0, 5, &[]),
        receipt(8, 0, 6, &[]),
        receipt(10, 4, 0, &[4, 4]),
        raw[..4].to_vec(),
    ] {
        assert!(check(&bad).is_err());
    }
    let mut wrong = raw.clone();
    wrong[4] = 8;
    assert!(check(&wrong).is_err());
    let refused = check(&receipt(5, 0, 1, &[])).unwrap();
    assert_eq!(refused["processed"], 0);
    assert_eq!(refused["status"], "stopped");
}

#[test]
#[ignore = "Read-only. Uses the running single-player map to obtain a real preview without dispatch."]
fn live_preview_only() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let pid = p.pid;
    let world = crate::world_session::source(&mut p).unwrap();
    let image = p.image_path();
    let items = Game::new(&mut p, base)
        .read_items(image.as_deref())
        .unwrap();
    let source = Source::new(
        pid,
        world,
        crate::hidden_catalog::catalog_token(pid, &items).unwrap(),
    );
    let selected = items
        .iter()
        .filter(|r| r.qty > 0)
        .map(|it| Selection {
            name_en: it.name_en.clone(),
            slot: format!("0x{:X}", it.slot),
            before: it.qty,
        })
        .collect::<Vec<_>>();
    let start = std::time::Instant::now();
    let result = preview(&source, &selected).unwrap();
    let rows = result["rows"].as_array().unwrap();
    assert_eq!(rows.len(), selected.len());
    let count = rows.iter().filter(|r| r["allowed"] == true).count();
    println!(
        "PREVIEW {count}/{} available, {}ms",
        rows.len(),
        start.elapsed().as_millis()
    );
    for r in rows.iter().filter(|v| {
        matches!(
            v["name_en"].as_str(),
            Some(
                "ladder"
                    | "rusty_sceleton_saber"
                    | "coal"
                    | "holey_boot"
                    | "rusty_sceleton_heavy_mace"
            )
        )
    }) {
        println!(
            "ITEM {} {} {} {} {}",
            r["name_en"], r["allowed"], r["per_item"], r["materials"], r["reason"]
        );
    }
    let Some(idx) = rows.iter().position(|r| r["allowed"] == true) else {
        return;
    };
    let s = &selected[idx];
    let rev = rows[idx]["revision"].as_str().unwrap();
    assert!(!rev.is_empty());
    // Refusing a mismatched revision and excess quantity must precede submission.
    assert!(apply(&source, s, "x", 1).is_err());
    assert!(apply(&source, s, rev, 0).is_err());
    assert!(apply(&source, s, rev, MAX_STEP + 1).is_err());
    with_stock(&source, |p, world, cat| {
        let recipe = cat.lookup(p, s)?;
        let job = Job {
            world,
            cat,
            selection: s,
            recipe,
            count: 1,
            receipt: OnceCell::new(),
        };
        job.recheck(p)?;
        job.inputs(p)?;
        Ok(())
    })
    .unwrap();
}

#[test]
fn safe_counts_respect_game_settings_and_biome_limits() {
    assert_eq!(model::quota(false, 999, 0x400000), 999);
    assert_eq!(model::quota(true, 999, 0), 200);
    assert_eq!(model::quota(true, 999, 0x400000), 50);
    assert_eq!(model::fits(90, 999, 3), 303);
    assert_eq!(model::fits(997, 999, 3), 0);
    assert_eq!(model::fits(10000, 999, 1), 0);
    let stopped = native::verify(&receipt(8, 2, 7, &[0, 4]), 8, 4, &mixed()).unwrap();
    assert_eq!(stopped["processed"], 2);
    assert_eq!(stopped["status"], "stopped");
}
