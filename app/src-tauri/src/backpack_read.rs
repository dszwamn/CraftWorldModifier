//! Keep the roster, inventory names and carried items on one connection.
use super::{BACKPACK_BASE_CAPACITY, BACKPACK_BEGIN};
use ctw_game::{Dwarf, Game};
use ctw_memory::MemorySource;
use serde_json::{json, Value};

#[derive(PartialEq, Eq, Debug, Clone)]
pub(crate) struct Contents {
    pub(crate) begin: u32,
    pub(crate) end: u32,
    pub(crate) cap: u32,
    pub(crate) capacity: i32,
    pub(crate) ids: Vec<i32>,
}

pub(crate) fn contents<M: MemorySource>(game: &Game<'_, M>, address: u32) -> Result<Contents, String> {
    let bad = "背包信息不完整，请刷新";
    let array = game
        .peek_bytes(address.checked_add(BACKPACK_BEGIN).ok_or(bad)?, 12)
        .filter(|v| v.len() == 12)
        .ok_or(bad)?;
    let pointer = |i| u32::from_le_bytes(array[i..i + 4].try_into().unwrap());
    let (begin, end, cap) = (pointer(0), pointer(4), pointer(8));
    let capacity = game
        .peek_i32(address.checked_add(BACKPACK_BASE_CAPACITY).ok_or(bad)?)
        .ok_or(bad)?;
    if !(0..=256).contains(&capacity) {
        return Err("矮人背包上限读数无效".into());
    }
    if (begin, end, cap) != (0, 0, 0)
        && (![begin, end, cap]
            .iter()
            .all(|&p| ctw_game::valid_runtime_pointer(p as i32) && p % 4 == 0)
            || end < begin
            || cap < end
            || end - begin > 256 * 4)
    {
        return Err("矮人背包数组结构无效".into());
    }
    let len = (end - begin) as usize;
    let ids = if len == 0 {
        vec![]
    } else {
        game.peek_bytes(begin, len)
            .filter(|bytes| bytes.len() == len)
            .ok_or(bad)?
            .chunks_exact(4)
            .map(|v| i32::from_le_bytes(v.try_into().unwrap()))
            .collect()
    };
    Ok(Contents {
        begin,
        end,
        cap,
        capacity,
        ids,
    })
}

pub(super) fn capacity_and_used<M: MemorySource>(
    game: &Game<'_, M>,
    address: u32,
) -> Result<(i32, usize), String> {
    let first = contents(game, address)?;
    if first != contents(game, address)? {
        return Err("读取时背包发生变化，请再次提交".into());
    }
    Ok((first.capacity, first.ids.len()))
}

pub(super) fn checked_capacity<M: MemorySource>(game: &Game<'_, M>, address: u32) -> Option<i32> {
    let first = contents(game, address).ok()?;
    (first == contents(game, address).ok()?).then_some(first.capacity)
}

fn snapshot<M: MemorySource>(
    game: &mut Game<'_, M>,
    pid: u32,
    image: Option<&str>,
    dwarf: &Dwarf,
) -> Result<Value, String> {
    let first = contents(game, dwarf.address)?;
    let mut labels = std::collections::HashMap::new();
    if !first.ids.is_empty() {
        if let Ok(items) = game.read_items(image) {
            let map = super::item_display_names(&super::read_config());
            for item in items {
                if first.ids.contains(&item.index) {
                    let label = map
                        .get(&item.name_en.to_lowercase())
                        .cloned()
                        .unwrap_or_else(|| item.name_en.clone());
                    labels.insert(item.index, (item.name_en, label));
                }
            }
        }
    }
    if contents(game, dwarf.address)? != first {
        return Err("读取期间背包发生变化，请刷新".into());
    }
    let items: Vec<_> = first
        .ids
        .iter()
        .map(|id| {
            let (name_en, label) = labels
                .get(id)
                .cloned()
                .unwrap_or_else(|| (String::new(), format!("物品 #{id}")));
            json!({"id":id,"name_en":name_en,"name":label})
        })
        .collect();
    Ok(json!({
        "ok":true,"pid":pid,"idx":dwarf.index,"address":format!("0x{:X}",dwarf.address),"native_name":dwarf.name,
        "items":items,"count":items.len(),"capacity":first.capacity,"base_capacity":first.capacity,
        "capacity_ptr":format!("0x{:X}",first.cap),"capacity_bonus":Value::Null,
        "capacity_note":"显示基础容量，未计入装备加成",
        "vector":{"begin":format!("0x{:X}",first.begin),"end":format!("0x{:X}",first.end)},
        "state":"verified"
    }))
}

pub(super) fn read(idx: i32) -> Result<Value, String> {
    super::dwarf_details::read(super::dwarf_details::Target::Index(idx), snapshot)
}

#[cfg(test)]
fn capacity_plan(
    rows: &[(i32, String, i32, usize)],
    idx: i32,
    all: bool,
    target: i32,
) -> Result<Value, String> {
    let mut seen = std::collections::BTreeSet::new();
    if !(1..=256).contains(&target)
        || !rows.iter().any(|r| r.0 == idx)
        || rows
            .iter()
            .any(|r| !seen.insert(r.0) || !(0..=256).contains(&r.2) || r.3 > 256)
    {
        return Err("容量需为 1 至 256 的整数，且居民名单须完整".into());
    }
    let mut blocked = 0;
    let mut changed = 0;
    let mut minimum = 1;
    let mut items = 0;
    let mut output = Vec::new();
    for (index, name, before, count) in rows.iter().filter(|r| all || r.0 == idx) {
        // Equipment bonuses are unknown. Never rely on them to discard
        // excess items or to permit a reduction below the carried count.
        let unsafe_shrink = target < *before && (target as usize) < *count;
        blocked += usize::from(unsafe_shrink);
        changed += usize::from(*before != target);
        minimum = minimum.max((*count).min(*before as usize));
        items += *count;
        output.push(json!({"index":index,"name":name,"before":before,"target":target,"count":count,"blocked":unsafe_shrink}));
    }
    Ok(
        json!({"ok":true,"read_only":true,"applied":false,"rows":output,"blocked":blocked,
        "eligible":blocked==0,"changed":if blocked==0 {changed}else{0},"items":items,"minimum":minimum,
        "unselected":rows.len()-output.len(),"all":all}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capacity_preview_is_atomic_and_counts_duplicates() {
        let people = [
            (1, "甲".into(), 8, 6),
            (2, "乙".into(), 5, 2),
            (4, "乙".into(), 3, 5),
        ];
        let one = capacity_plan(&people, 2, false, 3).unwrap();
        assert_eq!(one["unselected"], 2);
        assert_eq!(one["changed"], 1);
        assert_eq!(one["items"], 2);
        let all = capacity_plan(&people, 2, true, 3).unwrap();
        assert_eq!(all["minimum"], 6);
        assert_eq!(all["blocked"], 1);
        assert_eq!(all["changed"], 0);
        assert_eq!(all["items"], 13);
        assert_eq!(capacity_plan(&people, 1, true, 6).unwrap()["changed"], 3);
        assert!(capacity_plan(&people, 3, false, 6).is_err());
        assert!(capacity_plan(&people, 1, true, 257).is_err());
        assert!(capacity_plan(&people, 1, true, 0).is_err());
        assert!(capacity_plan(&[people[0].clone(), people[0].clone()], 1, true, 5).is_err());
    }
    use ctw_memory::MockMemory;
    use std::cell::Cell;
    const WORKER: u32 = 0x10000;
    fn sample(header: [u32; 3], ids: &[i32]) -> MockMemory {
        let mut m = MockMemory::new();
        m.map(
            WORKER + BACKPACK_BEGIN,
            header.iter().flat_map(|v| v.to_le_bytes()).collect(),
        );
        m.map(WORKER + BACKPACK_BASE_CAPACITY, 3i32.to_le_bytes().to_vec());
        if !ids.is_empty() {
            m.map(0x24000, ids.iter().flat_map(|v| v.to_le_bytes()).collect());
        }
        m
    }
    fn worker() -> Dwarf {
        Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 4,
            address: WORKER,
            name: "样本".into(),
            gender: 1,
            x: 0.,
            y: 0.,
            hp: None,
            max_hp: None,
            satiety: None,
        }
    }
    #[test]
    fn carried_items_keep_duplicates_and_identity_even_without_labels() {
        let mut m = sample([0x24000, 0x2400c, 0x24010], &[8, 8, 42]);
        let value = snapshot(&mut Game::new(&mut m, 0), 123, None, &worker()).unwrap();
        assert_eq!(value["pid"], 123);
        assert_eq!(value["idx"], 4);
        assert_eq!(value["address"], "0x10000");
        assert_eq!(value["count"], 3);
        assert_eq!(value["items"][1]["id"], 8);
        assert_eq!(value["items"][2]["name"], "物品 #42");
    }
    #[test]
    fn empty_is_distinct_from_partial_or_malformed() {
        for header in [[0; 3], [0x24000, 0x24000, 0x24004]] {
            let mut m = sample(header, &[]);
            let row = snapshot(&mut Game::new(&mut m, 0), 1, None, &worker()).unwrap();
            assert_eq!(row["count"], 0);
            assert_eq!(row["capacity"], 3);
        }
        for header in [
            [0, 0, 0x24000],
            [0x24000, 0x24008, 0x24004],
            [0x24000, 0x24003, 0x24008],
            [0x24000, 0x24404, 0x24404],
            [0x24000, 0x24004, 0x24004],
        ] {
            let mut m = sample(header, &[]);
            assert!(contents(&Game::new(&mut m, 0), WORKER).is_err());
        }
    }
    struct Changing(MockMemory, Cell<bool>);
    impl MemorySource for Changing {
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            if addr == 0x24000 && self.1.replace(true) {
                return Ok(7i32.to_le_bytes().to_vec());
            }
            self.0.read(addr, len)
        }
        fn write(&mut self, _addr: u32, _bytes: &[u8]) -> ctw_memory::Result<()> {
            panic!("read only")
        }
        fn read_build(&self) -> Option<u32> {
            Some(ctw_memory::STEAM_27313933)
        }
    }
    #[test]
    fn same_length_item_change_invalidates_the_entire_read() {
        let mut m = Changing(sample([0x24000, 0x24004, 0x24004], &[8]), Cell::new(false));
        assert!(snapshot(&mut Game::new(&mut m, 0), 1, None, &worker())
            .unwrap_err()
            .contains("背包发生变化"));
    }
}
