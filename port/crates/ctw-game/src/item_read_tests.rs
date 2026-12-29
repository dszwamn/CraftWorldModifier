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
        3 => native(row, b"WoOd-2", heap),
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
    let mut source = inventory(5, |i, row, heap| {
        native(row, format!("Some_Long_Name_{i:02}").as_bytes(), heap)
    });
    source.split_reads = true;
    let (items, _, _) = compare_readers(&mut source);
    assert_eq!(items[4].name_en, "some_long_name_04");
}

#[test]
fn isolated_invalid_names_and_misaligned_ids_are_quarantined() {
    for bad_id in [false, true] {
        let mut source = inventory(2, |i, row, heap| {
            if i == 0 || bad_id {
                native(row, b"stone", heap);
                put(row, 0x50, 0);
            } else {
                row[NAME..NAME + 5].copy_from_slice(b"bad\xff!");
            }
        });
        let report = Game::new(&mut source, BASE).read_inventory(None).unwrap();
        assert_eq!((report.items.len(), report.skipped()), (1, 1));
        assert_eq!(report.items[0].index, 0);
        assert_eq!(report.examples, [1]);
        assert_eq!(report.invalid_name, usize::from(!bad_id));
        assert_eq!(report.invalid_index, usize::from(bad_id));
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
fn unreadable_quantities_isolate_the_slot_and_optional_shop_fields_default_to_zero() {
    for offset in [0x8c, 0x1ec] {
        let mut source = inventory(2, |i, row, heap| {
            native(row, format!("wood_{i}").as_bytes(), heap)
        });
        source.hole = Some(START + STRIDE as u32 + offset);
        let report = Game::new(&mut source, BASE).read_inventory(None).unwrap();
        assert_eq!(report.unreadable_quantity, 1);
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].name_en, "wood_0");
    }
    let mut source = inventory(2, |i, row, heap| {
        native(row, format!("stone_{i}").as_bytes(), heap)
    });
    source.hole = Some(START + 0x19c);
    let (items, _, _) = compare_readers(&mut source);
    assert_eq!((items[0].shop_qty, items[0].shop_price), (0, 10));
    assert_eq!(items[1].shop_qty, 3);
}

#[test]
fn grouped_heap_names_preserve_slot_order_and_reject_truncated_strings() {
    let mut source = inventory(3, |i, row, heap| {
        if i == 0 {
            heap.extend_from_slice(b"material_first_01\0material_later_02\0material_third_03\0");
        }
        put(row, NAME, HEAP + [18, 0, 36][i]);
        put(row, NAME + 16, 17);
        put(row, NAME + 20, 31);
    });
    let (items, _, _) = compare_readers(&mut source);
    assert_eq!(items[0].name_en, "material_later_02");
    assert_eq!(items[1].name_en, "material_first_01");
    assert_eq!(items[2].name_en, "material_third_03");
    source.truncate = Some((HEAP, 1));
    let scan = Game::new(&mut source, BASE).read_inventory(None).unwrap();
    assert_eq!(scan.examples, [1]);
    assert_eq!(scan.items, [items[0].clone(), items[2].clone()]);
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

#[test]
fn mod_2096_of_2097_keeps_physical_indices_across_a_gap() {
    for gap in [0usize, 127, 128, 1072, 2096] {
        let mut source = inventory(2097, |i, row, heap| {
            if i != gap {
                native(row, format!("item_{i}").as_bytes(), heap);
            }
        });
        let (items, _, _) = compare_readers(&mut source);
        assert_eq!(items.len(), 2096);
        for (item, i) in items.iter().zip((0..2097).filter(|&i| i != gap)) {
            assert_eq!(item.index, i as i32);
            assert_eq!(item.slot, START + (i * STRIDE) as u32);
            assert_eq!(item.name_en, format!("item_{i}"));
            assert_eq!(item.qty, (i as i32 - 1).max(0));
        }
    }
}

#[test]
fn mod_ids_are_read_in_full_in_both_modes_and_never_lossily_alias_real_items() {
    let ids = [
        "x",
        "3D.Block",
        "_alt",
        "pack:stone-2",
        "家具_木门",
        "a.long.mod.id.with.dots",
        "Mixed_Case",
        "a",
        "iron",
        "界",
    ];
    let boundary = "m".repeat(item_offsets::MAX_ID_BYTES);
    let too_long = "m".repeat(item_offsets::MAX_ID_BYTES + 1);
    let invalid: [&[u8]; 7] = [
        b" \xffWoOd-2 \0x",
        b"iron\xff",
        b"iron\0suffix",
        b"../file",
        b"__proto__",
        too_long.as_bytes(),
        b"<img>",
    ];
    let mut source = inventory(ids.len() + 1 + invalid.len(), |i, row, heap| {
        let bytes = if i < ids.len() {
            ids[i].as_bytes()
        } else if i == ids.len() {
            boundary.as_bytes()
        } else {
            invalid[i - ids.len() - 1]
        };
        native(row, bytes, heap);
    });
    let (items, _, _) = compare_readers(&mut source);
    assert_eq!(items.len(), ids.len() + 1);
    let mut game = Game::new(&mut source, BASE);
    for (row, expected) in items.iter().zip(ids.into_iter().chain([boundary.as_str()])) {
        assert_eq!(row.name_en, expected.to_lowercase());
        assert_eq!(game.resource_name(row.slot), row.name_en);
    }
    let report = game.read_inventory(None).unwrap();
    assert_eq!(report.invalid_name, invalid.len());
    assert_eq!(report.examples.len(), 6);
    assert_eq!(report.items[8].name_en, "iron");
}

#[test]
fn case_collisions_are_all_excluded_and_rejected_slots_are_bounded() {
    let mut source = inventory(7, |i, row, heap| {
        native(
            row,
            ["wood", "WOOD", "x", "WoOd", "_ore", "X", "coal"][i].as_bytes(),
            heap,
        );
    });
    let scan = Game::new(&mut source, BASE).read_inventory(None).unwrap();
    assert_eq!(scan.duplicate_name, 5);
    assert_eq!(scan.examples, [0, 1, 2, 3, 5]);
    assert_eq!(
        scan.items.iter().map(|v| v.index).collect::<Vec<_>>(),
        [4, 6]
    );
    assert_eq!(
        super::item_by_index(&scan.items, 4).unwrap().name_en,
        "_ore"
    );
    for id in [-1, 0, 1, 5, 7, i32::MAX] {
        assert!(super::item_by_index(&scan.items, id).is_none());
    }
    let mut collision = inventory(3, |i, row, heap| {
        native(row, if i == 2 { b"coal" } else { b"wood" }, heap);
    });
    collision.hole = Some(START + 0x8c);
    let scan = Game::new(&mut collision, BASE)
        .read_inventory(None)
        .unwrap();
    assert_eq!(scan.unreadable_quantity, 1);
    assert_eq!(scan.duplicate_name, 1);
    assert_eq!(scan.items[0].name_en, "coal");
}

#[test]
fn empty_or_systemically_misaligned_steam_catalogs_still_fail() {
    for variant in 0..3 {
        let mut source = inventory(12, |i, row, heap| {
            if variant == 1 {
                native(row, b"wood", heap);
            }
            if variant == 2 {
                native(row, format!("item_{i}").as_bytes(), heap);
                if i > 2 {
                    put(row, 0x50, i as u32 + 1);
                }
            }
        });
        assert!(Game::new(&mut source, BASE)
            .read_items(None)
            .unwrap_err()
            .contains("无法可靠识别"));
    }
}

#[test]
fn large_mod_table_stays_batched_and_does_not_renumber_the_last_item() {
    let n = item_offsets::MAX_SLOTS as usize;
    let mut source = inventory(n, |i, row, heap| {
        native(row, format!("mod_{i}").as_bytes(), heap);
        if i == 4095 {
            put(row, 0x50, u32::MAX);
        }
    });
    let scan = Game::new(&mut source, BASE).read_inventory(None).unwrap();
    assert_eq!(scan.skipped(), 1);
    assert_eq!(scan.items.last().unwrap().index, n as i32 - 1);
    assert!(source.max_read.get() <= 128 * STRIDE);
    assert!(source.calls.get() <= 6 + n.div_ceil(128));
}
