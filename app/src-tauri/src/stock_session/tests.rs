use super::*;
mod steam;
fn items() -> Vec<Item> {
    [
        ("wood", 5),
        ("stone", 0),
        ("bread", 8),
        ("gold", 12),
        ("ore", 100_000),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (name, qty))| Item {
        table: ctw_game::ItemTable {
            start: TABLE,
            count: 5,
            stride: 0x290,
        },
        index: i as i32,
        slot: 0x500000 + i as u32 * 0x290,
        name_en: name.into(),
        qty,
        dec: qty,
        enc: 0,
        shop_qty: 1,
        shop_price: 2,
    })
    .collect()
}
fn source(items: &[Item]) -> Source {
    Source::new(
        72,
        "a".repeat(64),
        crate::hidden_catalog::catalog_token(72, items).unwrap(),
    )
}
fn slot(row: &Item) -> String {
    format!("0x{:X}", row.slot)
}
fn select(list: &[Item]) -> Request {
    let rows = InventorySelection::parse(
        72,
        &json!({"WOOD":{"slot":slot(&list[0]),"before":5,"qty":0},
        "stone":{"slot":slot(&list[1]),"before":0,"qty":13},
        "bread":{"slot":slot(&list[2]),"before":8,"qty":8}}),
    )
    .unwrap();
    Request::Rows(rows, Scope::Selected, vec![])
}
fn apply(
    items: &mut [Item],
    src: &Source,
    req: Request,
    locks: &ItemLocks,
) -> Result<(Value, Value)> {
    let plan = Plan::build(src, items, req, locks)?;
    let undo = plan.payload(src, true);
    let redo = plan.payload(src, false);
    let targets: Vec<_> = plan
        .changes()
        .map(|t| (t.row.index as usize, t.after))
        .collect();
    if !plan.preview {
        for (i, n) in targets {
            items[i].qty = n;
        }
    }
    Ok((undo, redo))
}
#[test]
fn history_only_contains_changes_and_zero_is_a_valid_original() {
    let mut data = items();
    let src = source(&data);
    let locks = ItemLocks::default();
    let selection = select(&data);
    let (undo, redo) = apply(&mut data, &src, selection, &locks).unwrap();
    assert_eq!(undo["items"].as_array().unwrap().len(), 2);
    assert_eq!((data[0].qty, data[1].qty, data[3].qty), (0, 13, 12));
    data[2].qty = 6;
    let (src, req) = history(&undo).unwrap();
    apply(&mut data, &src, req, &locks).unwrap();
    assert_eq!((data[0].qty, data[1].qty, data[2].qty), (5, 0, 6));
    let (_, req) = history(&redo).unwrap();
    apply(&mut data, &src, req, &locks).unwrap();
    assert_eq!((data[0].qty, data[1].qty, data[2].qty), (0, 13, 6));
    data[1].qty = 12;
    let before = data.clone();
    assert!(apply(&mut data, &src, history(&undo).unwrap().1, &locks).is_err());
    assert_eq!(before, data);
}
#[test]
fn single_confirms_slot_amount_and_target_and_rejects_legacy_or_forged_history() {
    let data = items();
    let src = source(&data);
    let locks = ItemLocks::default();
    let one = |prior| single(&src, "wood".into(), slot(&data[0]), prior, 0, true).unwrap();
    assert!(Plan::build(&src, &data, one(4), &locks).is_err());
    let plan = Plan::build(&src, &data, one(5), &locks).unwrap();
    let reply = plan.reply(&src);
    assert_eq!(reply["enabled"], true);
    assert_eq!(reply["verified"][0]["qty"], 0);
    let mut h = plan.payload(&src, true);
    assert!(history(&h).is_ok());
    h["qty"] = json!(4);
    assert!(history(&h).is_err());
    assert!(history(&json!({"kind":"item","name":"wood","qty":1})).is_err());
}
#[test]
fn already_open_confirmation_cannot_move_to_a_different_catalog_or_duplicate_id() {
    let mut data = items();
    let src = source(&data);
    let req = select(&data);
    data[3].name_en = "Wood".into();
    assert!(Plan::build(&src, &data, req, &ItemLocks::default()).is_err());
    assert!(Plan::build(&source(&data), &data, select(&data), &ItemLocks::default()).is_err());
}
#[test]
fn all_requires_the_same_target_quantities_world_and_catalog_even_when_zero() {
    let mut data = items();
    let src = source(&data);
    let locks = ItemLocks::default();
    let preview = Plan::build(
        &src,
        &data,
        Request::Whole {
            quantity: 8,
            snapshot: None,
        },
        &locks,
    )
    .unwrap();
    let reply = preview.reply(&src);
    assert_eq!(reply["total"], 5);
    for k in ["added", "increased", "decreased", "unchanged", "skipped"] {
        assert_eq!(reply[k], 1, "{k}")
    }
    assert_eq!(reply["written"], 0);
    assert_eq!(reply["changed_values"], 3);
    let digest = reply["snapshot"].as_str().unwrap();
    let confirm = |quantity| Request::Whole {
        quantity,
        snapshot: Some(digest.into()),
    };
    let mut other = src.clone();
    other.world_session = "b".repeat(64);
    assert!(Plan::build(&other, &data, confirm(8), &locks).is_err());
    assert!(Plan::build(&src, &data, confirm(0), &locks).is_err());
    data[2].qty = 9;
    assert!(Plan::build(&src, &data, confirm(8), &locks).is_err());
    data[2].qty = 8;
    let (undo, _) = apply(&mut data, &src, confirm(8), &locks).unwrap();
    assert_eq!(
        data.iter().map(|i| i.qty).collect::<Vec<_>>(),
        [8, 8, 8, 8, 100_000]
    );
    apply(&mut data, &src, history(&undo).unwrap().1, &locks).unwrap();
    assert_eq!(data, items());
    let zero = Plan::build(
        &src,
        &data,
        Request::Whole {
            quantity: 0,
            snapshot: None,
        },
        &locks,
    )
    .unwrap()
    .reply(&src);
    assert_eq!(zero["cleared"], 3);
    assert_eq!(zero["unchanged"], 1);
}
#[test]
fn zero_lock_survives_new_locks_but_not_stale_polls_wrong_targets_or_world_changes() {
    let data = items();
    let src = source(&data);
    let mut locks = ItemLocks::default();
    locks.sync(Some(src.pid));
    let old = locks.start(&src, &[("WOOD".into(), 0)]);
    let current = locks.start(&src, &[("stone".into(), 13)]);
    assert!(!locks.tick(old, |_| panic!("old timer ran")));
    assert!(locks.tick(current, |targets| {
        assert_eq!(targets.len(), 2);
        Ok(())
    }));
    assert!(locks.remove(&src, "wood", 1).is_err());
    assert!(Plan::build(
        &src,
        &data,
        Request::Whole {
            quantity: 10,
            snapshot: None
        },
        &locks
    )
    .is_err());
    assert!(Plan::build(&src, &data, select(&data), &locks).is_ok());
    let mut other = src.clone();
    other.world_session = "d".repeat(64);
    assert!(locks.remove(&other, "wood", 0).is_err());
    locks.remove(&src, "wood", 0).unwrap();
    assert!(locks.tick(current, |targets| {
        assert_eq!(targets.len(), 1);
        Ok(())
    }));
    locks.observe(&other);
    assert!(!locks.tick(current, |_| panic!("old world ran")));
    assert!(locks.targets.is_empty());
    let next = locks.start(&other, &[("wood".into(), 1)]);
    assert!(!locks.tick(next, |_| Err("lost row".into())));
    assert!(locks.targets.is_empty());
}
#[test]
fn common_list_cannot_start_a_lock_for_an_item_outside_the_confirmed_rows() {
    let data = items();
    let src = source(&data);
    let Request::Rows(selection, _, _) = select(&data) else {
        unreachable!()
    };
    let req = Request::Rows(selection, Scope::Quick, vec![("ore".into(), 1)]);
    assert!(Plan::build(&src, &data, req, &ItemLocks::default()).is_err());
}

use ctw_game::{item_offsets as it, item_qty_offsets as q, offsets};
use ctw_memory::{MemorySource, MockMemory};
const TABLE: u32 = 0x500000;
const OWNER: u32 = 0x420000;
const MONEY: u32 = (offsets::V1_GOLD_ENC - q::ENC1) / it::SLOT_SIZE;

fn table() -> MockMemory {
    let mut mem = MockMemory::new();
    mem.map(it::V1_WORLD, OWNER.to_le_bytes().to_vec());
    mem.map(OWNER + it::ARR_START, TABLE.to_le_bytes().to_vec());
    let n = MONEY + 1;
    mem.map(
        OWNER + it::ARR_END,
        (TABLE + n * it::SLOT_SIZE).to_le_bytes().to_vec(),
    );
    mem.map(TABLE, vec![0; (n * it::SLOT_SIZE) as usize]);
    let fixtures = items();
    for i in 0..n {
        let (id, count) = match fixtures.get(i as usize) {
            Some(row) => (row.name_en.clone(), row.qty),
            _ if i == MONEY => ("money".to_owned(), 40),
            _ => (format!("test_{i}"), i as i32),
        };
        let at = TABLE + i * it::SLOT_SIZE;
        mem.write(at + it::NAME_EN, id.as_bytes()).unwrap();
        for (off, word) in [
            (it::RESOURCE_ID, i as i32),
            (q::ENC1, 123),
            (q::ENC2, 555),
            (q::DEC1, 123 ^ count),
            (q::DEC2, 555 ^ count),
        ] {
            mem.write(at + off, &word.to_le_bytes()).unwrap();
        }
    }
    mem
}
fn scan(mem: &mut MockMemory) -> Vec<Item> {
    let rows = Game::new(mem, 0)
        .read_items(Some("CraftTheWorld.exe"))
        .unwrap();
    assert_eq!(rows.len(), (MONEY + 1) as usize);
    rows
}
fn perform(mem: &mut MockMemory, src: &Source, req: Request) -> Result<(Value, Value)> {
    let rows = scan(mem);
    let plan = Plan::build(src, &rows, req, &ItemLocks::default())?;
    commit(mem, 0, &rows, &plan, false, |_| Ok(()))?;
    Ok((plan.reply(src), plan.payload(src, true)))
}

#[test]
fn checked_inventory_roundtrip_includes_preview_payment_and_undo() {
    let mut mem = table();
    let data = scan(&mut mem);
    let src = source(&data);
    let original = mem.snapshot();
    let (reply, undo) = perform(&mut mem, &src, select(&data)).unwrap();
    assert_eq!(reply["changed_values"], 2);
    let now = scan(&mut mem);
    assert_eq!((now[0].qty, now[1].qty), (0, 13));
    assert_eq!(&data[2..], &now[2..]);
    let (owner, req) = history(&undo).unwrap();
    perform(&mut mem, &owner, req).unwrap();
    assert_eq!(mem.snapshot(), original);
    let (preview, _) = perform(
        &mut mem,
        &src,
        Request::Whole {
            quantity: 0,
            snapshot: None,
        },
    )
    .unwrap();
    assert_eq!(original, mem.snapshot());
    let (result, undo) = perform(
        &mut mem,
        &src,
        Request::Whole {
            quantity: 0,
            snapshot: Some(preview["snapshot"].as_str().unwrap().into()),
        },
    )
    .unwrap();
    assert_eq!(result["written"], MONEY - 1);
    assert_eq!(result["skipped"], 1);
    assert_eq!(Game::new(&mut mem, 0).read_money(), Some(0));
    for item in scan(&mut mem) {
        assert_eq!(item.qty, if item.index == 4 { 100_000 } else { 0 });
    }
    perform(&mut mem, &src, history(&undo).unwrap().1).unwrap();
    assert_eq!(mem.snapshot(), original);
}
#[test]
fn periodic_lock_checks_the_actual_record_and_never_moves_to_a_replaced_table() {
    let mut mem = table();
    let rows = scan(&mut mem);
    let src = source(&rows);
    let req = single(&src, "gold".into(), slot(&rows[3]), 12, 40, true).unwrap();
    let plan = Plan::build(&src, &rows, req, &ItemLocks::default()).unwrap();
    commit(&mut mem, 0, &rows, &plan, false, |_| Ok(())).unwrap();
    let fixed = mem.snapshot();
    Game::new(&mut mem, 0)
        .write_item_quantity(rows[3].slot, 0)
        .unwrap();
    assert!(commit(&mut mem, 0, &rows, &plan, false, |_| Ok(())).is_err());
    commit(&mut mem, 0, &rows, &plan, true, |_| Ok(())).unwrap();
    assert_eq!(fixed, mem.snapshot());
    assert_eq!(Game::new(&mut mem, 0).read_money(), Some(40));
    for (addr, bytes) in [
        (OWNER + it::ARR_START, 0x777000u32.to_le_bytes()),
        (rows[3].slot + it::RESOURCE_ID, 5u32.to_le_bytes()),
        (rows[3].slot + it::NAME_EN, *b"iron"),
    ] {
        let mut other = mem.clone();
        other.write(addr, &bytes).unwrap();
        let before = other.snapshot();
        assert!(commit(&mut other, 0, &rows, &plan, true, |_| Ok(())).is_err());
        assert_eq!(before, other.snapshot());
    }
}
#[test]
fn world_change_and_torn_last_selected_pair_both_prevent_first_write() {
    let mut mem = table();
    let rows = scan(&mut mem);
    let src = source(&rows);
    let plan = Plan::build(&src, &rows, select(&rows), &ItemLocks::default()).unwrap();
    let original = mem.snapshot();
    let mut checks = 0;
    assert!(commit(&mut mem, 0, &rows, &plan, false, |_| {
        checks += 1;
        if checks == 2 {
            Err("world changed".into())
        } else {
            Ok(())
        }
    })
    .is_err());
    assert_eq!(checks, 2);
    assert_eq!(mem.snapshot(), original);
    mem.write(rows[2].slot + q::DEC2, &0i32.to_le_bytes())
        .unwrap();
    let torn = mem.snapshot();
    assert!(commit(&mut mem, 0, &rows, &plan, false, |_| Ok(())).is_err());
    assert_eq!(torn, mem.snapshot());
}

#[test]
fn refill_keeps_extra_and_satisfied_rows_in_the_confirmation_but_out_of_history() {
    let mut mem = table();
    let original = mem.snapshot();
    let rows = scan(&mut mem);
    let src = source(&rows);
    let saved = json!({"item_quick_settings":{
        "wood":{"qty":1,"lock":true},"stone":{"qty":80,"lock":true},"bread":{"qty":8,"lock":false}
    }});
    let settings = json!({
        "wood":{"slot":slot(&rows[0]),"before":5,"qty":1,"lock":true},
        "stone":{"slot":slot(&rows[1]),"before":0,"qty":80,"lock":true},
        "bread":{"slot":slot(&rows[2]),"before":8,"qty":8,"lock":false}
    });
    let request = || {
        let (selection, preferences) =
            crate::parse_quick_request(&saved, src.pid, &settings, true).unwrap();
        assert_eq!(preferences.len(), 2);
        Request::Rows(selection, Scope::TopUp, vec![])
    };
    let mut locks = ItemLocks::default();
    locks.targets.insert("wood".into(), 5);
    assert!(Plan::build(&src, &rows, request(), &locks).is_ok());
    locks.targets.insert("stone".into(), 0);
    assert!(Plan::build(&src, &rows, request(), &locks).is_err());
    let (reply, undo) = perform(&mut mem, &src, request()).unwrap();
    assert_eq!(reply["top_up"], true);
    assert_eq!(reply["applied"], 3);
    assert_eq!(reply["locked"], 0);
    assert_eq!(reply["changed_values"], 1);
    assert_eq!(undo["items"].as_array().unwrap().len(), 1);
    assert_eq!(undo["items"][0]["name_en"], "stone");
    let mut target = serde_json::Map::new();
    crate::update_history_reentry_target(&mut target, "item_quick", &undo).unwrap();
    assert_eq!(target["items"], undo["items"]);
    assert!(crate::update_history_reentry_target(&mut target, "item", &undo).is_err());
    let after = scan(&mut mem);
    assert_eq!(after[1].qty, 80);
    assert_eq!(after[0], rows[0]);
    assert_eq!(&after[2..], &rows[2..]);
    assert!(perform(&mut mem, &src, request()).is_err());
    perform(&mut mem, &src, history(&undo).unwrap().1).unwrap();
    assert_eq!(original, mem.snapshot());
}
