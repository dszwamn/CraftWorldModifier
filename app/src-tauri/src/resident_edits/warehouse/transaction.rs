//! Verify every affected bag and stock slot before changing the first one.
//! The same transaction handles both directions and records the bytes to
//! restore in case the current (including partially written) bag fails.
use super::*;

pub(super) trait Stock<M: MemorySource> {
    fn matches(&self, m: &mut M, rows: &[StockChange], after: bool) -> Result<()>;
    fn update(&self, m: &mut M, rows: &[StockChange], reverse: bool) -> Result<()>;
}
struct Table<'a> {
    items: &'a [Item],
    base: u32,
}
impl<M: MemorySource> Stock<M> for Table<'_> {
    fn matches(&self, m: &mut M, rows: &[StockChange], after: bool) -> Result<()> {
        let game = Game::new(m, self.base);
        let mut selected = Vec::with_capacity(rows.len());
        for row in rows {
            let supply = &row.item;
            let slot = ctw_game::item_by_index(self.items, supply.id).ok_or(DIFFERENT)?;
            if slot.index != supply.id
                || slot.name_en != supply.key
                || slot.slot != supply.slot
                || category(&game, slot.slot)? != supply.category
            {
                return Err(DIFFERENT.into());
            }
            if supply.key.eq_ignore_ascii_case("money") {
                let expected = supply.count + if after { row.add } else { 0 };
                if game.read_money() != Some(expected as u32) {
                    return Err("金币余额与预期不一致，请刷新回仓预览。".into());
                }
            }
            selected.push(slot);
        }
        let table = self.items.first().ok_or(DIFFERENT)?.table;
        let now = game.inventory_counts(table.start, table.count as usize, &selected)?;
        if now.len() != rows.len()
            || now
                .iter()
                .zip(rows)
                .any(|(&n, r)| n != r.item.count + if after { r.add } else { 0 })
        {
            return Err("相关物品的库存已变化。请重新核对，不能覆盖新库存。".into());
        }
        Ok(())
    }
    fn update(&self, m: &mut M, rows: &[StockChange], reverse: bool) -> Result<()> {
        let ops = rows
            .iter()
            .map(|s| {
                let (old, new) = (s.item.count, s.item.count + s.add);
                if reverse {
                    (s.item.slot, new, old)
                } else {
                    (s.item.slot, old, new)
                }
            })
            .collect::<Vec<_>>();
        Game::new(m, self.base)
            .write_item_quantities_checked(&ops)
            .map(|_| ())
    }
}

fn validate_bag(m: &mut impl MemorySource, base: u32, b: &BagChange, after: bool) -> Result<()> {
    let mut game = Game::new(m, base);
    let worker = b.initial.address;
    let live = contents(&game, worker)?;
    if live != b.pack(after)
        || worn(&mut game, worker)? != b.initial.equipped
        || live.begin == 0
        || live.cap < b.initial.pack.end
        || !ctw_game::valid_runtime_pointer(worker as i32)
    {
        return Err(format!(
            "{} 的背包或装备已变化，请重新预览。",
            b.initial.label
        ));
    }
    Ok(())
}
fn raw(ids: &[i32]) -> Vec<u8> {
    ids.iter().flat_map(|v| v.to_le_bytes()).collect()
}

fn write_bag(m: &mut impl MemorySource, base: u32, b: &BagChange, to: &Contents) -> Result<()> {
    let original = &b.initial.pack;
    if to.begin != original.begin
        || to.end > original.end
        || to.end > to.cap
        || to.begin.checked_add((to.ids.len() * 4) as u32) != Some(to.end)
    {
        return Err(DIFFERENT.into());
    }
    let tail = b
        .initial
        .address
        .checked_add(crate::BACKPACK_BEGIN + 4)
        .ok_or(DIFFERENT)?;
    if !to.ids.is_empty() {
        let bytes = raw(&to.ids);
        if m.read(to.begin, bytes.len()).ok().as_deref() != Some(&bytes) {
            m.write(to.begin, &bytes).map_err(|_| "背包整理未完成")?;
        }
    }
    m.write(tail, &to.end.to_le_bytes())
        .map_err(|_| "背包件数未确认")?;
    if contents(&Game::new(m, base), b.initial.address)? != *to {
        return Err("背包回读不符".into());
    }
    Ok(())
}

pub(super) fn commit<M: MemorySource>(
    m: &mut M,
    base: u32,
    transfer: &Transfer,
    reverse: bool,
    stock: &impl Stock<M>,
) -> Result<()> {
    let changes = &transfer.bags;
    if changes.is_empty() || transfer.stock.is_empty() {
        return Err("没有可转移的物品。".into());
    }
    // Reject aliased buffers. The dormant part is relevant during undo.
    let mut spans = Vec::new();
    let mut originals = Vec::new();
    for b in changes {
        validate_bag(m, base, b, reverse)?;
        let pack = &b.initial.pack;
        spans.push((pack.begin, pack.end));
        if pack.ids.len() > 256
            || pack.ids.len() <= b.kept.len()
            || pack.begin.checked_add(pack.ids.len() as u32 * 4) != Some(pack.end)
        {
            return Err(DIFFERENT.into());
        }
        let bytes = m
            .read(pack.begin, pack.ids.len() * 4)
            .map_err(|_| DIFFERENT)?;
        if bytes.len() != pack.ids.len() * 4 {
            return Err(DIFFERENT.into());
        }
        originals.push(bytes);
    }
    spans.sort_unstable();
    if spans.windows(2).any(|p| p[0].1 > p[1].0) {
        return Err("多个居民共用了背包空间，已取消。".into());
    }
    stock.matches(m, &transfer.stock, reverse)?;
    let mut touched = 0;
    let mut stock_attempted = false;
    let attempt = (|| -> Result<()> {
        for b in changes {
            touched += 1;
            write_bag(m, base, b, &b.pack(!reverse))?;
        }
        stock_attempted = true;
        stock.update(m, &transfer.stock, reverse)?;
        stock.matches(m, &transfer.stock, !reverse)?;
        for b in changes {
            validate_bag(m, base, b, !reverse)?;
        }
        Ok(())
    })();
    if let Err(why) = attempt {
        // The stock API itself checks each quantity and rolls back partial
        // writes. Reverse a completed stock change if later verification failed.
        let mut restored = true;
        if stock_attempted && stock.matches(m, &transfer.stock, reverse).is_err() {
            if stock.matches(m, &transfer.stock, !reverse).is_ok() {
                let _ = stock.update(m, &transfer.stock, !reverse);
            }
            restored = stock.matches(m, &transfer.stock, reverse).is_ok();
        }
        for i in (0..touched).rev() {
            let b = &changes[i];
            let start = b.initial.pack.begin;
            // Include the failed bag and the previously unused tail on undo.
            if m.read(start, originals[i].len()).ok().as_ref() != Some(&originals[i]) {
                let _ = m.write(start, &originals[i]);
            }
            let before = b.pack(reverse);
            let _ = write_bag(m, base, b, &before);
            restored &= m.read(start, originals[i].len()).ok().as_ref() == Some(&originals[i])
                && validate_bag(m, base, b, reverse).is_ok();
        }
        if restored {
            return Err(format!("{why}。已核实原背包和库存未变。"));
        }
        return Err(format!(
            "{why}。未能完整核实回退，请立即查看背包和库存，勿重复提交。"
        ));
    }
    Ok(())
}

pub(super) fn run(
    p: &mut LiveProcess,
    plan: &Transfer,
    locks: &ItemLocks,
    reverse: bool,
) -> Result<()> {
    supported(p)?;
    let (items, signature) = table(p, plan.owner.pid)?;
    if signature != plan.catalog {
        return Err(DIFFERENT.into());
    }
    for row in &plan.stock {
        if let Some(why) = blocked(&row.item, row.add, locks) {
            return Err(format!("{} · {why}", row.item.title));
        }
    }
    let image = p.image_path();
    let base = p.base;
    let world = World::new(plan.owner.pid, plan.owner.world_session.clone())?;
    let _frame = p
        .suspend()
        .map_err(|_| "暂时无法核对同一帧，未转移物品。")?;
    world.check(p)?;
    let roster = Game::new(p, base).read_dwarf_roster(image.as_deref())?;
    if roster.skipped() != 0
        || crate::vital_session::roster_key(&world.token, &roster.rows).as_ref()
            != Some(&plan.owner.roster_key)
    {
        return Err("居民名单已变化，请重新选择。".into());
    }
    for b in &plan.bags {
        let d = roster.rows.get(b.initial.index as usize).ok_or(DIFFERENT)?;
        if d.address != b.initial.address
            || d.hero.is_some()
            || !d.hp.is_some_and(|n| n.is_finite() && n > 0.)
        {
            return Err(DIFFERENT.into());
        }
    }
    world.check(p)?;
    commit(
        p,
        base,
        plan,
        reverse,
        &Table {
            items: &items,
            base,
        },
    )
}

#[cfg(test)]
#[test]
#[ignore = "live single-player preview preconditions only. No suspend, write or commit."]
fn current_inventory_and_worn_gear_only() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let scan = crate::read_dwarves_from(&mut p);
    let owner = Owner {
        pid: p.pid,
        world_session: scan.world_session.clone().unwrap(),
        roster_key: scan.roster_key.clone().unwrap(),
    };
    let load = Load::collect(
        &mut p,
        &scan,
        &owner,
        Scope {
            all: true,
            indices: vec![],
            include_equipment: false,
        },
    )
    .unwrap();
    let guard = crate::checked_locks(owner.pid).unwrap();
    let ids = load.preview(&guard, 22)["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|x| x["blocked"].is_null())
        .map(|x| x["id"].as_i64().unwrap() as i32)
        .collect::<Vec<_>>();
    if ids.is_empty() {
        println!("No available items.");
        return;
    }
    let t = load.select(ids, &guard).unwrap();
    let (items, signature) = table(&mut p, owner.pid).unwrap();
    assert_eq!(signature, t.catalog);
    let base = p.base;
    let table = Table {
        items: &items,
        base,
    };
    for b in &t.bags {
        validate_bag(&mut p, base, b, false).unwrap();
    }
    table.matches(&mut p, &t.stock, false).unwrap();
    println!(
        "PRECONDITIONS_ONLY checked {} slots, {} planned units, {} workers.",
        t.stock.len(),
        t.units(),
        t.bags.len()
    );
}

#[test]
fn stock_after_missing_first_and_middle_slots_is_transferred_and_restored_by_id() {
    use ctw_game::{item_offsets as it, item_qty_offsets as q};
    use ctw_memory::MockMemory;
    const WORLD: u32 = 0x500000;
    const START: u32 = 0x80020000;
    let mut mem = MockMemory::new();
    let stride = it::SLOT_SIZE;
    mem.map(it::V1_WORLD, WORLD.to_le_bytes().to_vec());
    mem.map(WORLD + it::ARR_START, START.to_le_bytes().to_vec());
    mem.map(
        WORLD + it::ARR_END,
        (START + 4 * stride).to_le_bytes().to_vec(),
    );
    mem.map(START, vec![0; 4 * stride as usize]);
    for (id, name) in [(1u32, "wood"), (3, "sand")] {
        let slot = START + id * stride;
        mem.write(slot + it::NAME_EN, name.as_bytes()).unwrap();
        for (k, n) in [
            (it::RESOURCE_ID, id),
            (q::DEC1, 7),
            (q::DEC2, 7),
            (CATEGORY, 8),
        ] {
            mem.write(slot + k, &n.to_le_bytes()).unwrap();
        }
    }
    let before = mem.snapshot();
    let items = Game::new(&mut mem, 0)
        .read_items(Some("CraftTheWorld.exe"))
        .unwrap();
    assert_eq!(items.len(), 2);
    let table = Table {
        items: &items,
        base: 0,
    };
    let changes = [StockChange {
        item: Supply {
            id: 3,
            key: "sand".into(),
            title: "沙子".into(),
            slot: START + 3 * stride,
            count: 7,
            category: 8,
        },
        add: 4,
    }];
    let mut missing = changes.clone();
    missing[0].item.id = 2;
    assert!(table.matches(&mut mem, &missing, false).is_err());
    table.matches(&mut mem, &changes, false).unwrap();
    table.update(&mut mem, &changes, false).unwrap();
    table.matches(&mut mem, &changes, true).unwrap();
    assert_eq!(
        Game::new(&mut mem, 0).peek_i32(START + stride + q::DEC1),
        Some(7)
    );
    table.update(&mut mem, &changes, true).unwrap();
    assert!(before == mem.snapshot());
}
