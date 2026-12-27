//! Inventory reader regression tests. Nothing here opens a process.
use super::{item_offsets, read_layout::ReadLayout, Game, Item};
use ctw_memory::{MemError, MemorySource, MockMemory, STEAM_27501645, STEAM_27594712};
use std::cell::Cell;

const BASE: u32 = 0x400000;
const WORLD: u32 = 0x9100_0000;
const START: u32 = 0x7fff_fe00;
const HEAP: u32 = 0x9300_0000;
const STRIDE: usize = 0x298;
const NAME: usize = 0x5c;

struct Inventory {
    data: MockMemory,
    build: u32,
    calls: Cell<usize>,
    max_read: Cell<usize>,
    split_reads: bool,
    hole: Option<u32>,
    truncate: Option<(u32, usize)>,
    change: Option<u32>,
    seen: Cell<bool>,
}

impl MemorySource for Inventory {
    fn read_build(&self) -> Option<u32> {
        Some(self.build)
    }

    fn read(&self, address: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        self.calls.set(self.calls.get() + 1);
        self.max_read.set(self.max_read.get().max(len));
        if self.change == Some(address) && self.seen.replace(true) {
            return Ok((WORLD + 0x2000).to_le_bytes().to_vec());
        }
        if (self.split_reads && len > 64)
            || self
                .hole
                .is_some_and(|p| (address..address + len as u32).contains(&p))
        {
            return Err(MemError::Unmapped { addr: address, len });
        }
        let mut bytes = self.data.read(address, len)?;
        if self
            .truncate
            .is_some_and(|(ptr, min_len)| address == ptr && len >= min_len)
        {
            bytes.pop();
        }
        Ok(bytes)
    }

    fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
        panic!("inventory reads must not write")
    }
}

fn put(row: &mut [u8], offset: usize, value: u32) {
    row[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn native(row: &mut [u8], text: &[u8], heap: &mut Vec<u8>) {
    let header = &mut row[NAME..NAME + 24];
    header.fill(0);
    put(header, 16, text.len() as u32);
    if text.len() <= 15 {
        header[..text.len()].copy_from_slice(text);
        put(header, 20, 15);
    } else {
        put(header, 0, HEAP + heap.len() as u32);
        put(header, 20, text.len() as u32);
        heap.extend_from_slice(text);
        heap.extend_from_slice(&[0; 8]);
    }
}

fn inventory(count: usize, mut fill: impl FnMut(usize, &mut [u8], &mut Vec<u8>)) -> Inventory {
    let mut data = MockMemory::new();
    let mut rows = vec![0; count * STRIDE];
    let mut heap = Vec::new();
    for (index, row) in rows.chunks_exact_mut(STRIDE).enumerate() {
        let i = index as u32;
        put(row, 0x50, i);
        put(row, 0x8c, i.wrapping_sub(1) ^ 0xa5a5_0001);
        put(row, 0x1ec, 0xa5a5_0001);
        put(row, 0x19c, 2 + i);
        put(row, 0x1a0, 10 + i);
        fill(index, row, &mut heap);
    }
    for build in [STEAM_27594712, STEAM_27501645] {
        let layout = ReadLayout::for_build(Some(build));
        data.map(BASE + layout.world, WORLD.to_le_bytes().to_vec());
    }
    data.map(WORLD + 0x1c, START.to_le_bytes().to_vec())
        .map(
            WORLD + 0x20,
            (START + rows.len() as u32).to_le_bytes().to_vec(),
        )
        .map(START, rows)
        .map(HEAP, heap);
    Inventory {
        data,
        build: STEAM_27594712,
        calls: Cell::new(0),
        max_read: Cell::new(0),
        split_reads: false,
        hole: None,
        truncate: None,
        change: None,
        seen: Cell::new(false),
    }
}

// The previous Steam build has the same resource fields but uses the
// original scalar reader. Compare all public fields, including raw counts.
fn compare_readers(source: &mut Inventory) -> (Vec<Item>, usize, usize) {
    source.build = STEAM_27501645;
    let reference = Game::new(source, BASE).read_items(None).unwrap();
    let scalar = source.calls.replace(0);
    source.build = STEAM_27594712;
    let items = Game::new(source, BASE).read_items(None).unwrap();
    assert_eq!(items, reference);
    (items, scalar, source.calls.replace(0))
}

#[test]
fn current_inventory_batches_inline_records_and_nearby_heap_names() {
    // 2,539 distinct IDs in the local catalog, 1,078 longer than 15 bytes.
    for (long, gap, budget) in [(0, 0, 50), (1078, 0, 150), (1078, 128, 1120)] {
        let mut source = inventory(2539, |i, row, heap| {
            let id = if i < long {
                heap.resize(heap.len() + gap, 0);
                format!("Long_resource_name_{i}")
            } else {
                format!("Item_{i}")
            };
            native(row, id.as_bytes(), heap);
        });
        let (items, scalar, batched) = compare_readers(&mut source);
        assert_eq!(items.len(), 2539);
        assert_eq!(items[0].qty, 0);
        assert_eq!(items[2538].qty, 2537);
        assert_eq!((items[2538].shop_qty, items[2538].shop_price), (2540, 2548));
        eprintln!("rows=2539 heap={long} gap={gap} scalar={scalar} batched={batched}");
        assert!(source.max_read.get() <= 128 * STRIDE);
        assert!(batched < budget);
    }
}

#[test]
fn names_match_native_inline_heap_and_both_legacy_fallbacks() {
    let mut source = inventory(8, |index, row, heap| match index {
        0 => native(row, b"ww_bee", heap),
        1 => native(row, b"A12345678901234", heap),
        2 => native(row, b"A123456789012345", heap),
        3 => native(row, b" \xffWoOd-2 \0x", heap),
        4 => {
            put(row, NAME, HEAP + heap.len() as u32);
            put(row, NAME + 16, 7);
            put(row, NAME + 20, 31);
            heap.extend_from_slice(b"HeAp_Id");
        }
        5 => {
            put(row, NAME, HEAP + heap.len() as u32);
            put(row, NAME + 16, 65);
            heap.extend_from_slice(b"Raw-Pointer\0");
            heap.extend_from_slice(&[0; 20]);
        }
        6 => row[NAME..NAME + 8].copy_from_slice(b"Fixed_01"),
        _ => native(row, &[b'B'; 64], heap),
    });
    let (items, _, _) = compare_readers(&mut source);
    let names: Vec<_> = items.iter().map(|item| item.name_en.as_str()).collect();
    assert_eq!(
        &names[..7],
        &[
            "ww_bee",
            "a12345678901234",
            "a123456789012345",
            "wood-2",
            "heap_id",
            "Raw-Pointer",
            "Fixed_01"
        ]
    );
    assert_eq!(names[7], "b".repeat(64));
    let game = Game::new(&mut source, BASE);
    for item in items {
        assert_eq!(game.resource_name(item.slot), item.name_en);
    }
}

#[test]
fn fragmented_sources_still_use_scalar_reads() {
    let mut source = inventory(5, |_, row, heap| native(row, b"Some_Long_Name_01", heap));
    source.split_reads = true;
    let (items, _, _) = compare_readers(&mut source);
    assert_eq!(items[4].name_en, "some_long_name_01");
}

#[test]
fn invalid_names_and_misaligned_ids_never_produce_partial_steam_results() {
    for bad_id in [false, true] {
        let mut source = inventory(2, |i, row, heap| {
            if i == 0 || bad_id {
                native(row, b"stone", heap);
                put(row, 0x50, 0);
            } else {
                row[NAME..NAME + 5].copy_from_slice(b"bad\xff!");
            }
        });
        let error = Game::new(&mut source, BASE).read_items(None).unwrap_err();
        assert_eq!(error, "资源表校验不完整：1 / 2 条");
    }
}

#[test]
fn rechecks_world_and_both_table_bounds_and_does_not_cache_names() {
    let mut source = inventory(1, |_, row, heap| native(row, b"Long_Material_01", heap));
    let mut game = Game::new(&mut source, BASE);
    assert_eq!(
        game.read_items(None).unwrap()[0].name_en,
        "long_material_01"
    );
    game.mem.data.write(HEAP, b"Long_Material_02").unwrap();
    assert_eq!(
        game.read_items(None).unwrap()[0].name_en,
        "long_material_02"
    );
    for addr in [
        BASE + game.reads.world,
        WORLD + item_offsets::ARR_START,
        WORLD + item_offsets::ARR_END,
    ] {
        game.mem.change = Some(addr);
        game.mem.seen.set(false);
        assert!(game.read_items(None).unwrap_err().contains("发生变化"));
    }
}

#[test]
fn truncated_blocks_and_heap_groups_fall_back_without_reusing_previous_rows() {
    for address in [START + 128 * STRIDE as u32, HEAP] {
        let mut source = inventory(131, |i, row, heap| {
            native(row, format!("Material_Extra_{i}").as_bytes(), heap);
        });
        source.truncate = Some((address, 65));
        let (items, _, _) = compare_readers(&mut source);
        assert_eq!(items[128].name_en, "material_extra_128");
        assert_eq!(items[130].qty, 129);
    }
}

#[test]
fn unreadable_required_fields_fail_and_optional_shop_fields_default_to_zero() {
    for (offset, expected) in [
        (0x8c, "读取资源数量失败"),
        (0x1ec, "读取资源数量校验字段失败"),
    ] {
        let mut source = inventory(2, |_, row, heap| native(row, b"wood", heap));
        source.hole = Some(START + STRIDE as u32 + offset);
        assert_eq!(
            Game::new(&mut source, BASE).read_items(None).unwrap_err(),
            expected
        );
    }
    let mut source = inventory(2, |_, row, heap| native(row, b"stone", heap));
    source.hole = Some(START + 0x19c);
    let (items, _, _) = compare_readers(&mut source);
    assert_eq!((items[0].shop_qty, items[0].shop_price), (0, 10));
    assert_eq!(items[1].shop_qty, 3);
}

#[test]
fn grouped_heap_names_preserve_slot_order_and_reject_truncated_strings() {
    let mut source = inventory(3, |i, row, heap| {
        if i == 0 {
            heap.extend_from_slice(b"material_first_01\0material_later_02\0");
        }
        put(row, NAME, HEAP + if i == 1 { 0 } else { 18 });
        put(row, NAME + 16, 17);
        put(row, NAME + 20, 31);
    });
    let (items, _, _) = compare_readers(&mut source);
    assert_eq!(items[0].name_en, "material_later_02");
    assert_eq!(items[1].name_en, "material_first_01");
    assert_eq!(items[0].name_en, items[2].name_en);
    source.truncate = Some((HEAP, 1));
    assert!(Game::new(&mut source, BASE).read_items(None).is_err());
}

#[test]
fn bad_bounds_fail_before_any_slot_read() {
    for span in [0, 1, (item_offsets::MAX_SLOTS + 1) * STRIDE as u32] {
        let mut source = inventory(1, |_, row, heap| native(row, b"wood", heap));
        source
            .data
            .write(WORLD + 0x20, &(START + span).to_le_bytes())
            .unwrap();
        assert!(Game::new(&mut source, BASE).read_items(None).is_err());
        assert_eq!(source.calls.get(), 3);
    }
}

#[test]
fn short_table_words_and_quantities_are_not_usable() {
    for addr in [WORLD + 0x1C, WORLD + 0x20, START + 0x8C, START + 0x1EC] {
        let mut source = inventory(1, |_, row, heap| native(row, b"stone", heap));
        source.split_reads = true;
        source.truncate = Some((addr, 1));
        assert!(Game::new(&mut source, BASE).read_items(None).is_err());
    }
}

#[test]
fn standalone_names_read_one_header_and_only_follow_heap_storage() {
    let mut source = inventory(2, |i, row, heap| {
        let id: &[u8] = if i == 0 {
            b"ww_bee"
        } else {
            b"Long_Material_01"
        };
        native(row, id, heap);
    });
    let game = Game::new(&mut source, BASE);
    assert_eq!(game.resource_name(START), "ww_bee");
    assert_eq!(game.mem.calls.replace(0), 1);
    assert_eq!(
        game.resource_name(START + STRIDE as u32),
        "long_material_01"
    );
    assert_eq!(game.mem.calls.replace(0), 2);
    // A recording may only map the individual fields of the header.
    game.mem.truncate = Some((START + NAME as u32, 24));
    assert_eq!(game.resource_name(START), "ww_bee");
}

#[test]
fn legacy_inventory_retains_its_stride_filtering_and_v2_detection() {
    let mut data = MockMemory::new();
    let stride = item_offsets::SLOT_SIZE;
    let mut rows = vec![0; 2 * stride as usize];
    let row = &mut rows[stride as usize..];
    native(row, b"Legacy_Name", &mut Vec::new());
    put(row, 0x50, 1);
    put(row, 0x8c, 99 ^ 17);
    put(row, 0x1e4, 17);
    put(row, 0x194, 3);
    put(row, 0x198, 7);
    data.map(BASE + item_offsets::V1_WORLD, WORLD.to_le_bytes().to_vec())
        .map(WORLD + 0x1c, START.to_le_bytes().to_vec())
        .map(WORLD + 0x20, (START + 2 * stride).to_le_bytes().to_vec())
        .map(START, rows);
    let items = Game::new(&mut data, BASE)
        .read_items(Some("CraftTheWorld"))
        .unwrap();
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!((item.index, item.slot), (1, START + stride));
    assert_eq!(item.name_en, "legacy_name");
    assert_eq!((item.qty, item.shop_qty, item.shop_price), (99, 3, 7));
    assert!(Game::new(&mut data, BASE)
        .read_items(Some("Dragon"))
        .unwrap_err()
        .contains("v2"));
}
