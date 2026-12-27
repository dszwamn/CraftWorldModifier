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
            assert_eq!(now[item.index as usize].qty, next);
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
        let first = all[0].slot;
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
        let before = game.inventory_counts(first, all.len(), &sample).unwrap();
        assert_eq!(before, sample.iter().map(|r| r.qty).collect::<Vec<_>>());
        println!(
            "live read {} slots, {} in stock, {} selected identifiers validated",
            all.len(),
            all.iter().filter(|r| r.qty > 0).count(),
            sample.len()
        );
        assert_eq!(end - first, layout.resource_size * all.len() as u32);
        let mut m = MockMemory::new();
        m.map(root, owner.to_le_bytes().to_vec());
        m.map(owner + it::ARR_START, first.to_le_bytes().to_vec());
        m.map(owner + it::ARR_END, end.to_le_bytes().to_vec());
        let raw = p.read(first, (end - first) as usize).unwrap();
        // Only external string contents need separate storage. The catalog
        // and its slot positions stay byte-identical. No dump is saved.
        for (rec, item) in raw.chunks_exact(layout.resource_size as usize).zip(&all) {
            let h = it::NAME_EN as usize;
            let n = word(rec, h + 16) as usize;
            if word(rec, h + 20) > 15 && (2..=64).contains(&n) && n == item.name_en.len() {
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
        .inventory_counts(rows2[0].slot, rows2.len(), &available)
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
