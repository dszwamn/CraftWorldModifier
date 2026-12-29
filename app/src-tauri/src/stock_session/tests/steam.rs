//! Current inventory transaction checks. All changes, including undo and
//! lock polling, go to MockMemory only. No live handle enters commit().
use super::*;
use ctw_game::read_layout::ReadLayout;
use ctw_memory::STEAM_27594712;

struct StockCopy {
    mem: MockMemory,
    base: u32,
    build: u32,
}
impl MemorySource for StockCopy {
    fn read_build(&self) -> Option<u32> {
        Some(self.build)
    }
    fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        self.mem.read(addr, len)
    }
    fn write(&mut self, addr: u32, data: &[u8]) -> ctw_memory::Result<()> {
        self.mem.write(addr, data)
    }
}
fn word(data: &[u8], k: usize) -> u32 {
    u32::from_le_bytes(data[k..k + 4].try_into().unwrap())
}

impl StockCopy {
    fn rows(&mut self) -> Vec<Item> {
        let base = self.base;
        Game::new(self, base).read_items(None).unwrap()
    }
    fn apply(&mut self, src: &Source, request: Request) -> Result<(Value, Value)> {
        let rows = self.rows();
        let plan = Plan::build(src, &rows, request, &ItemLocks::default())?;
        let base = self.base;
        commit(self, base, &rows, &plan, false, |_| Ok(()))?;
        Ok((plan.reply(src), plan.payload(src, true)))
    }
    fn simulate(&mut self, names: &[&str]) {
        let initial = self.mem.snapshot();
        let all = self.rows();
        let src = source(&all);
        let mut settings = json!({});
        for name in names {
            let item = all
                .iter()
                .find(|r| r.name_en.eq_ignore_ascii_case(name))
                .unwrap();
            let next = if item.qty == 0 { 17 } else { item.qty - 1 };
            settings[*name] = json!({"slot":slot(item),"before":item.qty,"qty":next});
            let data = single(
                &src,
                item.name_en.clone(),
                slot(item),
                item.qty,
                next,
                false,
            )
            .unwrap();
            let (r, u) = self.apply(&src, data).unwrap();
            assert_eq!(r["readback_ok"], true);
            assert_eq!(r["after"], next);
            let now = self.rows();
            assert_eq!(ctw_game::item_by_index(&now, item.index).unwrap().qty, next);
            assert!(all
                .iter()
                .zip(&now)
                .all(|(a, b)| a == b || a.slot == item.slot));
            let (_, inverse) = history(&u).unwrap();
            self.apply(&src, inverse).unwrap();
            assert!(self.mem.snapshot() == initial);
            println!(
                "detached {} [{}] {} => {} => {} (original table restored)",
                name, item.index, item.qty, next, item.qty
            );
        }
        let selection = InventorySelection::parse(src.pid, &settings).unwrap();
        let batch = Request::Rows(selection, Scope::Selected, vec![]);
        let (reply, undo) = self.apply(&src, batch).unwrap();
        assert_eq!(reply["changed_values"], names.len());
        self.apply(&src, history(&undo).unwrap().1).unwrap();
        assert!(self.mem.snapshot() == initial);
        println!("detached {}-item batch + history restored", names.len());
    }
}

fn simulated(build: u32) -> StockCopy {
    let base = 0x401000u32;
    let layout = ReadLayout::for_build(Some(build));
    let size = layout.resource_size;
    let mut mem = MockMemory::new();
    let first = 0x90000000u32;
    let ids = ["dirt", "money", "holey_boot", "sand", "wood"];
    let end = first + ids.len() as u32 * size;
    mem.map(base + layout.world, OWNER.to_le_bytes().to_vec());
    mem.map(OWNER + it::ARR_START, first.to_le_bytes().to_vec());
    mem.map(OWNER + it::ARR_END, end.to_le_bytes().to_vec());
    mem.map(first, vec![0; (end - first) as usize]);
    for (i, id) in ids.iter().enumerate() {
        let at = first + i as u32 * size;
        let qty = if i == 2 || i == 3 {
            0
        } else {
            (i as u32 + 1) * 5
        };
        let key = layout.count_key;
        for (offset, v) in [
            (it::RESOURCE_ID, i as u32),
            (it::NAME_EN + 16, id.len() as u32),
            (it::NAME_EN + 20, 15),
            (q::DEC1, 1046 ^ qty),
            (key, 1046),
            (key + 4, 22398 ^ qty),
            (key + 8, 22398),
        ] {
            mem.write(at + offset, &v.to_le_bytes()).unwrap();
        }
        mem.write(at + it::NAME_EN, id.as_bytes()).unwrap();
    }
    StockCopy { base, mem, build }
}
#[test]
fn steam_current_and_previous_inventories_use_their_own_layout() {
    for build in [STEAM_27594712, ctw_memory::STEAM_27501645] {
        let mut copy = simulated(build);
        copy.simulate(&["holey_boot", "dirt", "money", "wood"]);
    }
}
#[test]
fn swapped_current_catalog_and_stale_rows_block_edits_and_locks() {
    let mut copy = simulated(STEAM_27594712);
    let rows = copy.rows();
    let src = source(&rows);
    let r = &rows[2];
    let plan = Plan::build(
        &src,
        &rows,
        single(&src, r.name_en.clone(), slot(r), 0, 19, true).unwrap(),
        &ItemLocks::default(),
    )
    .unwrap();
    let base = copy.base;
    commit(&mut copy, base, &rows, &plan, true, |_| Ok(())).unwrap();
    assert_eq!(copy.rows()[2].qty, 19);
    assert!(commit(&mut copy, base, &rows, &plan, false, |_| Ok(())).is_err());
    let l = ReadLayout::for_build(Some(STEAM_27594712));
    for (address, bad) in [
        (base + l.world, OWNER + 0x20),
        (OWNER + it::ARR_END, r.slot + it::SLOT_SIZE),
        (r.slot + it::RESOURCE_ID, 3),
    ] {
        let mut bad_copy = simulated(STEAM_27594712);
        bad_copy.mem.write(address, &bad.to_le_bytes()).unwrap();
        let old = bad_copy.mem.snapshot();
        assert!(commit(&mut bad_copy, base, &rows, &plan, true, |_| Ok(())).is_err());
        assert!(old == bad_copy.mem.snapshot());
    }
}
#[test]
#[ignore = "Reads the running inventory; all changes occur on a detached in-memory snapshot"]
fn current_world_inventory_replay() {
    let (mut copy, rows) = {
        let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
        let base = p.base;
        assert_eq!(p.read_only_build(), Some(STEAM_27594712));
        let mut game = Game::new(&mut p, base);
        let layout = ReadLayout::for_build(Some(STEAM_27594712));
        let all = game.read_items(None).unwrap();
        let root = base + layout.world;
        let owner = game.peek_i32(root).unwrap() as u32;
        let first = all[0].table.start;
        let count = all[0].table.count as usize;
        let end = game.peek_i32(owner + it::ARR_END).unwrap() as u32;
        let sample: Vec<_> = all
            .iter()
            .filter(|r| {
                matches!(
                    r.name_en.as_str(),
                    "dirt" | "money" | "holey_boot" | "boot_prodigal_son" | "stone" | "sand"
                )
            })
            .collect();
        let before = game.inventory_counts(first, count, &sample).unwrap();
        assert_eq!(before, sample.iter().map(|r| r.qty).collect::<Vec<_>>());
        println!(
            "live read {} slots, {} in stock, {} selected identifiers validated",
            all.len(),
            all.iter().filter(|r| r.qty > 0).count(),
            sample.len()
        );
        assert_eq!(end - first, layout.resource_size * count as u32);
        let mut m = MockMemory::new();
        m.map(root, owner.to_le_bytes().to_vec());
        m.map(owner + it::ARR_START, first.to_le_bytes().to_vec());
        m.map(owner + it::ARR_END, end.to_le_bytes().to_vec());
        let raw = p.read(first, (end - first) as usize).unwrap();
        // Only external string contents need separate storage. The catalog
        // and its slot positions stay byte-identical. No dump is saved.
        for item in &all {
            let offset = item.index as usize * layout.resource_size as usize;
            let rec = &raw[offset..offset + layout.resource_size as usize];
            let h = it::NAME_EN as usize;
            let n = word(rec, h + 16) as usize;
            if word(rec, h + 20) > 15
                && (1..=it::MAX_ID_BYTES).contains(&n)
                && n == item.name_en.len()
            {
                let mut name = item.name_en.as_bytes().to_vec();
                name.push(0);
                m.map(word(rec, h), name);
            }
        }
        m.map(first, raw);
        (
            StockCopy {
                base,
                mem: m,
                build: STEAM_27594712,
            },
            all,
        )
    };
    let rows2 = copy.rows();
    assert_eq!(rows.len(), rows2.len());
    assert!(rows
        .iter()
        .zip(&rows2)
        .all(|(a, b)| a.name_en == b.name_en && a.index == b.index && a.slot == b.slot));
    copy.simulate(&["holey_boot", "boot_prodigal_son", "dirt", "sand", "stone"]);
    let base = copy.base;
    let g = Game::new(&mut copy, base);
    let available = rows2
        .iter()
        .filter(|v| (0..=99_999).contains(&v.qty))
        .collect::<Vec<_>>();
    let verified = g
        .inventory_counts(
            rows2[0].table.start,
            rows2[0].table.count as usize,
            &available,
        )
        .unwrap();
    println!("readback {}/{} eligible items", verified.len(), rows2.len());
}

#[test]
#[ignore = "Check both real IPC handlers with equal original and target quantities. Zero changes."]
fn current_desktop_stock_preflight_no_change() {
    let stock = crate::read_items();
    assert!(stock.ok, "{:?}", stock.error);
    let pid = stock.pid.unwrap();
    let world = stock.world_session.unwrap();
    let catalog = stock.catalog_token.unwrap();
    for id in ["holey_boot", "boot_prodigal_son"] {
        let row = stock.items.iter().find(|i| i.name_en == id).unwrap();
        // A concurrent quantity change is rejected by commit before any write.
        let result = crate::modify_item_qty(
            pid,
            world.clone(),
            catalog.clone(),
            row.name_en.clone(),
            row.slot.clone(),
            row.qty,
            row.qty,
        );
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["readback_ok"], true);
        assert_eq!(result["changed"], false);
        assert_eq!(result["changed_values"], 0);
        assert_eq!(result["after"], row.qty);
        println!(
            "current read_items -> modify_item_qty: {} qty={} verified, unchanged",
            id, row.qty
        );
    }
}

#[test]
fn mod_holes_preserve_edits_batch_counts_locks_and_undo_including_zero_stock() {
    for build in [STEAM_27594712, ctw_memory::STEAM_27501645] {
        for hole in [0, 2, 4] {
            let mut copy = simulated(build);
            let initial = copy.rows();
            let original_source = source(&initial);
            let missing = &initial[hole];
            copy.mem
                .write(missing.slot + it::NAME_EN, &[0; 24])
                .unwrap();
            let rows = copy.rows();
            assert_eq!(rows.len(), 4);
            let src = source(&rows);
            assert_ne!(src, original_source);
            let untouched = copy.mem.snapshot();
            let changed =
                |s: &Source| single(s, "sand".into(), slot(&initial[3]), 0, 20, true).unwrap();
            assert!(copy
                .apply(&original_source, changed(&original_source))
                .is_err());
            assert!(copy
                .apply(
                    &src,
                    single(
                        &src,
                        missing.name_en.clone(),
                        slot(missing),
                        missing.qty,
                        11,
                        false
                    )
                    .unwrap()
                )
                .is_err());
            assert!(untouched == copy.mem.snapshot());

            copy.simulate(&["sand", "money"]);
            let plan = Plan::build(&src, &rows, changed(&src), &ItemLocks::default()).unwrap();
            let base = copy.base;
            commit(&mut copy, base, &rows, &plan, true, |_| Ok(())).unwrap();
            assert_eq!(ctw_game::item_by_index(&copy.rows(), 3).unwrap().qty, 20);
            let undo = plan.payload(&src, true);
            copy.apply(&src, history(&undo).unwrap().1).unwrap();
            assert!(untouched == copy.mem.snapshot());

            let full = |snapshot| Request::Whole {
                quantity: 42,
                snapshot,
            };
            let preview = copy.apply(&src, full(None)).unwrap().0;
            assert_eq!(preview["total"], 5);
            assert_eq!(preview["applied"], 4);
            assert_eq!(preview["skipped"], 1);
            assert!(untouched == copy.mem.snapshot());
            let snapshot = preview["snapshot"].as_str().unwrap().to_owned();
            let (result, undo) = copy.apply(&src, full(Some(snapshot))).unwrap();
            assert_eq!(result["written"], 4);
            assert!(copy.rows().iter().all(|row| row.qty == 42));
            copy.apply(&src, history(&undo).unwrap().1).unwrap();
            assert!(untouched == copy.mem.snapshot());
        }
    }
}

#[test]
fn mod_tail_hole_and_removed_tail_do_not_share_an_identity() {
    let mut copy = simulated(STEAM_27594712);
    let base = copy.base;
    let table = copy.rows()[0].table;
    let tail = table.slot(4).unwrap();
    copy.mem
        .write(tail + it::RESOURCE_ID, &12u32.to_le_bytes())
        .unwrap();
    let rows = copy.rows();
    let src = source(&rows);
    let r = &rows[2];
    let plan = Plan::build(
        &src,
        &rows,
        single(&src, r.name_en.clone(), slot(r), 0, 9, true).unwrap(),
        &ItemLocks::default(),
    )
    .unwrap();
    copy.mem
        .write(OWNER + it::ARR_END, &tail.to_le_bytes())
        .unwrap();
    assert_ne!(src, source(&copy.rows()));
    let snapshot = copy.mem.snapshot();
    assert!(commit(&mut copy, base, &rows, &plan, true, |_| Ok(())).is_err());
    assert!(snapshot == copy.mem.snapshot());
}

#[test]
fn mod_duplicate_id_blocks_both_names_but_other_shop_and_quick_rows_still_match() {
    let mut copy = simulated(STEAM_27594712);
    let initial = copy.rows();
    copy.mem
        .write(initial[4].slot + it::NAME_EN, b"DIRT")
        .unwrap();
    let rows = copy.rows();
    let src = source(&rows);
    assert_eq!(rows.len(), 3);
    assert!(copy
        .apply(
            &src,
            single(&src, "dirt".into(), slot(&initial[0]), 5, 20, false).unwrap()
        )
        .is_err());
    let quick = crate::quick_rows(
        &json!({"item_quick_settings":{
            "dirt":{"qty":10, "lock":false}, "sand":{"qty":10, "lock":false}
        }}),
        &rows,
        Some(src.pid),
    );
    assert_eq!(quick["items"][0]["available"], false);
    assert_eq!(quick["items"][1]["slot"], slot(&initial[3]));
    let cat = crate::procurement::Catalog::new(
        72,
        rows,
        &HashMap::new(),
        &HashMap::new(),
        &HashMap::new(),
    );
    let shop = cat.page(Some("sand".into()), None, None, None, true);
    assert_eq!(shop["rows"][0]["index"], 3);
    assert_eq!(shop["rows"][0]["stock"], 0);
    assert_eq!(
        cat.page(Some("dirt".into()), None, None, None, true)["total"],
        0
    );
}

/// Replays the reported slot count from simulated bytes, through the public
/// IPC data shape, back through stock validation, readback and undo.
#[test]
fn sparse_mod_ipc_roundtrip() {
    const COUNT: u32 = 2097;
    const GAP: u32 = 1024;
    const TARGET: u32 = 2051;
    let mut copy = simulated(STEAM_27594712);
    let base = copy.base;
    let cfg = ReadLayout::for_build(Some(copy.build));
    let start = 0x9800_0000;
    let mut buffer = vec![0; (COUNT * cfg.resource_size) as usize];
    for i in 0..COUNT {
        let offset = (i * cfg.resource_size) as usize;
        let r = &mut buffer[offset..offset + cfg.resource_size as usize];
        if i == GAP {
            continue;
        }
        let id = match i {
            0 => "dirt".into(),
            1 => "money".into(),
            TARGET => "mod:银锤.1".into(),
            _ => format!("test_{i}"),
        };
        let q = if i < 100 { i + 1 } else { 0 };
        for (at, value) in [
            (it::RESOURCE_ID, i),
            (it::NAME_EN + 16, id.len() as u32),
            (it::NAME_EN + 20, 15),
            (it::COUNT_DEC, q ^ 118),
            (cfg.count_key, 118),
            (cfg.count_key + 4, q ^ 234),
            (cfg.count_key + 8, 234),
            (cfg.shop, 2),
            (cfg.shop + 4, 7),
        ] {
            r[at as usize..at as usize + 4].copy_from_slice(&value.to_le_bytes());
        }
        r[it::NAME_EN as usize..it::NAME_EN as usize + id.len()].copy_from_slice(id.as_bytes());
    }
    copy.mem.map(start, buffer);
    copy.mem
        .write(OWNER + it::ARR_START, &start.to_le_bytes())
        .unwrap();
    copy.mem
        .write(
            OWNER + it::ARR_END,
            &(start + COUNT * cfg.resource_size).to_le_bytes(),
        )
        .unwrap();
    let before = copy.mem.snapshot();
    let render = |c: &mut StockCopy| {
        let scan = Game::new(c, base).read_inventory(None).unwrap();
        crate::inventory_response(scan, 123, Some("b".repeat(64)), &json!({}), None)
    };
    let first = render(&mut copy);
    assert_eq!(
        (first.slots, first.stocked, first.skipped, first.items.len()),
        (2097, 100, 1, 2096)
    );
    let src = Source::new(
        123,
        first.world_session.clone().unwrap(),
        first.catalog_token.clone().unwrap(),
    );
    let target = first
        .items
        .iter()
        .find(|r| r.index == TARGET as i32)
        .unwrap();
    assert_eq!(target.name_en, "mod:银锤.1");
    assert_eq!(
        target.slot,
        format!("0x{:X}", start + TARGET * cfg.resource_size)
    );
    let request = json!({"pid":123, "catalog_token":src.catalog_token,"world_session":src.world_session,
        "name_en":target.name_en,"slot":target.slot,"before":target.qty,"qty":37});
    let (reply, undo) = copy
        .apply(
            &src,
            single(
                &src,
                target.name_en.clone(),
                target.slot.clone(),
                target.qty,
                37,
                false,
            )
            .unwrap(),
        )
        .unwrap();
    let after = render(&mut copy);
    assert_eq!(after.stocked, 101);
    assert_eq!(after.catalog_token, first.catalog_token);
    assert!(first
        .items
        .iter()
        .zip(&after.items)
        .all(|(a, b)| a.slot == b.slot
            && a.index == b.index
            && b.qty == if a.index == TARGET as i32 { 37 } else { a.qty }));
    copy.apply(&src, history(&undo).unwrap().1).unwrap();
    assert!(copy.mem.snapshot() == before);
    if std::env::var_os("CTW_SYNTHETIC_MOD_UI").is_some() {
        println!(
            "CTW_MOD_INVENTORY={}",
            json!({"before":first,"request":request,"response":reply,"after":after})
        );
    }
}

#[test]
fn refresh_expires_stale_catalog_locks_but_not_newer_locks() {
    let mut copy = simulated(STEAM_27594712);
    let rows = copy.rows();
    let source = source(&rows);
    let mut locks = ItemLocks::default();
    locks.sync(Some(source.pid));
    let lock = [("wood".to_owned(), 15)];
    let initial = locks.start(&source, &lock);
    copy.mem.write(rows[2].slot + it::NAME_EN, &[0; 24]).unwrap();
    let base = copy.base;
    let scan = Game::new(&mut copy, base).read_inventory(None).unwrap();
    let changed = crate::inventory_response(
        scan, source.pid, Some(source.world_session.clone()), &json!({}), None,
    );
    let updated = locks.start(&source, &lock);
    locks.observe_inventory(initial, &changed);
    assert_eq!(locks.targets.len(), 1);
    locks.observe_inventory(updated, &changed);
    assert!(locks.targets.is_empty());
    assert!(!locks.tick(updated, |_| panic!("retired lock ran")));
}
