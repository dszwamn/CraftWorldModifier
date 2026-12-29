//! Read schemas only. Never use these values to attest native call or write support.
//! Steam 27501645: CraftWorld_steam.pdb 61AC04F1-CCDB-4192-8502-1C333FE5F852, age 2.
//! Steam 27408575: CraftWorld_steam.pdb 5DCCCFFE-27F6-42C5-9B6B-8A0DC0A4839F, age 2.
//! Steam 27313933: CraftWorld_steam.pdb E7E3BFE6-BB36-498B-9967-B2FACEAA1A41, age 2.
use super::{
    dwarf_offsets, item_offsets, offsets, time_offsets, valid_runtime_pointer, Game, MemorySource,
};

// A recognized Steam image without a complete, independently proven layout
// must fail closed. These values are deliberately outside the normal module
// data range and are never a substitute for a real offset.
const UNVERIFIED_STEAM_OFFSET: u32 = 0x7fff_0000;

#[derive(Debug, Clone, Copy)]
pub struct ReadLayout {
    pub steam: Option<u32>,
    pub world: u32,
    pub game: u32,
    pub workers: u32,
    pub enemies: u32,
    pub pet: u32,
    pub pet_component: u32,
    pub pet_house: u32,
    pub levels: u32,
    pub waves: u32,
    pub reciper: u32,
    pub daytime: u32,
    pub blocks: u32,
    pub size: u32,
    pub resource_size: u32,
    pub count_key: u32,
    pub shop: u32,
    pub gender: u32,
    pub library_types: Option<(u32, u32)>,
    /// Quest records are owned by QuestsManager. TaskManager is a separate
    /// scheduler and must not be used as the quest record container.
    pub quest_manager: Option<u32>,
    pub quest_vtable: Option<u32>,
    pub quest_manager_vtables: Option<(u32, u32)>,
    pub weather: Option<WeatherLayout>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeatherLayout {
    pub singleton: u32,
    pub vtable_1: u32,
    pub vtable_2: u32,
    pub lightning_state: u32,
    pub lightning_timer: u32,
}

const WEATHER_PRECIPITATION: u32 = 0x14;
impl ReadLayout {
    pub fn for_build(build: Option<u32>) -> Self {
        match build {
            Some(ctw_memory::STEAM_27313933) | Some(ctw_memory::STEAM_27408575) => {
                Self::verified_steam(build)
            }
            // Public symbols moved independently. Field lists confirm the
            // World, CraftResource, Worker and LibraryBehaviour members.
            Some(ctw_memory::STEAM_27501645) => Self {
                steam: build,
                world: 0xeb0ea0,
                game: 0xe8f568,
                workers: 0xe8f554,
                enemies: 0xe8f544,
                pet: 0xc7431c,
                pet_component: 0xc7452c,
                pet_house: 0xc747a8,
                levels: 0xe8f558,
                waves: 0xe94988,
                reciper: 0xe8e368,
                daytime: 0xc488a0,
                blocks: 0x468,
                size: 0x47c,
                resource_size: 0x298,
                count_key: 0x1ec,
                shop: 0x19c,
                gender: 0x938,
                library_types: Some((0xc6734c, 0xc6738c)),
                quest_manager: Some(0xe8f55c),
                quest_vtable: Some(0xc78d40),
                quest_manager_vtables: Some((0xc79350, 0xc79358)),
                weather: Some(WeatherLayout {
                    singleton: 0xe9007c,
                    vtable_1: 0xc8866c,
                    vtable_2: 0xc88674,
                    lightning_state: 0xeadd70,
                    lightning_timer: 0xeadd74,
                }),
            },
            // Steam 27594712. The object fields stayed compatible with the
            // previous Steam profile, while the singleton globals moved. The
            // The current DayTime vtable is taken from the matching PDB and is
            // still validated by the normal seven-float state checks.
            Some(ctw_memory::STEAM_27594712) => Self {
                steam: build,
                world: 0xeb2650,
                game: 0xe90560,
                workers: 0xe9054c,
                enemies: 0xe9053c,
                pet: 0xc75338,
                pet_component: 0xc75548,
                pet_house: 0xc757c4,
                levels: 0xe90550,
                waves: 0xe95980,
                reciper: 0xe8f360,
                daytime: 0xc498a0,
                blocks: 0x468,
                size: 0x47c,
                resource_size: 0x298,
                count_key: 0x1ec,
                shop: 0x19c,
                gender: 0x938,
                library_types: Some((0xc6834c, 0xc6838c)),
                quest_manager: Some(0xe90554),
                quest_vtable: Some(0xc79d60),
                quest_manager_vtables: Some((0xc7a370, 0xc7a378)),
                weather: Some(WeatherLayout {
                    singleton: 0xe91074,
                    vtable_1: 0xc8968c,
                    vtable_2: 0xc89694,
                    lightning_state: 0xeaf520,
                    lightning_timer: 0xeaf524,
                }),
            },
            Some(build) => Self::unverified_steam(build),
            None => Self {
                steam: None,
                world: item_offsets::V1_WORLD,
                game: offsets::V1_MANA_OBJ,
                workers: dwarf_offsets::V1_DWARF_MGR,
                enemies: super::creatures::creature_offsets::ENEMY_MANAGER_RVA,
                pet: 0xbc5230,
                pet_component: super::creatures::creature_offsets::PET_COMPONENT_VTABLE_RVA,
                pet_house: 0xbc56b8,
                levels: offsets::V1_XP_OFFSET,
                waves: offsets::V1_TIMER_OFFSET,
                reciper: 0xdc2428,
                daytime: time_offsets::V1_DAYTIME_VTABLE_RVA,
                blocks: 0x43c,
                size: 0x450,
                resource_size: item_offsets::SLOT_SIZE,
                count_key: item_offsets::COUNT_ENC,
                shop: 0x194,
                gender: dwarf_offsets::DWARF_GENDER,
                library_types: None,
                quest_manager: None,
                quest_vtable: None,
                quest_manager_vtables: None,
                weather: None,
            },
        }
    }

    fn verified_steam(build: Option<u32>) -> Self {
        Self {
            steam: build,
            world: 0xe9f6e8,
            game: 0xe7dec8,
            workers: 0xe7deb4,
            enemies: 0xe7dea4,
            pet: 0xc642dc,
            pet_component: 0xc644ec,
            pet_house: 0xc64768,
            levels: 0xe7deb8,
            waves: 0xe832e8,
            reciper: 0xe7ccc8,
            daytime: 0xc38890,
            blocks: 0x468,
            size: 0x47c,
            resource_size: 0x298,
            count_key: 0x1ec,
            shop: 0x19c,
            gender: 0x938,
            library_types: Some(if build == Some(ctw_memory::STEAM_27408575) {
                (0xc5730c, 0xc5734c)
            } else {
                (0xc572f8, 0xc57338)
            }),
            quest_manager: Some(0xe7debc),
            quest_vtable: Some(0xc68d00),
            quest_manager_vtables: Some((0xc69310, 0xc69318)),
            weather: Some(match build {
                Some(ctw_memory::STEAM_27408575) => WeatherLayout {
                    singleton: 0xe7e9dc,
                    vtable_1: 0xc7849c,
                    vtable_2: 0xc784a4,
                    lightning_state: 0xe9c6d8,
                    lightning_timer: 0xe9c6dc,
                },
                _ => WeatherLayout {
                    singleton: 0xe7e9dc,
                    vtable_1: 0xc7853c,
                    vtable_2: 0xc78544,
                    lightning_state: 0xe9c6d8,
                    lightning_timer: 0xe9c6dc,
                },
            }),
        }
    }

    fn unverified_steam(build: u32) -> Self {
        Self {
            steam: Some(build),
            world: UNVERIFIED_STEAM_OFFSET,
            game: UNVERIFIED_STEAM_OFFSET,
            workers: UNVERIFIED_STEAM_OFFSET,
            enemies: UNVERIFIED_STEAM_OFFSET,
            pet: UNVERIFIED_STEAM_OFFSET,
            pet_component: UNVERIFIED_STEAM_OFFSET,
            pet_house: UNVERIFIED_STEAM_OFFSET,
            levels: UNVERIFIED_STEAM_OFFSET,
            waves: UNVERIFIED_STEAM_OFFSET,
            reciper: UNVERIFIED_STEAM_OFFSET,
            daytime: UNVERIFIED_STEAM_OFFSET,
            blocks: UNVERIFIED_STEAM_OFFSET,
            size: UNVERIFIED_STEAM_OFFSET,
            resource_size: UNVERIFIED_STEAM_OFFSET,
            count_key: UNVERIFIED_STEAM_OFFSET,
            shop: UNVERIFIED_STEAM_OFFSET,
            gender: UNVERIFIED_STEAM_OFFSET,
            library_types: None,
            quest_manager: None,
            quest_vtable: None,
            quest_manager_vtables: None,
            weather: None,
        }
    }
}

impl<M: MemorySource> Game<'_, M> {
    /// Read Weather after checking the singleton and both native vtable
    /// entries. The lightning timer is diagnostic and may be absent while the
    /// world is between updates.
    pub fn read_weather_state(&self) -> Option<WeatherState> {
        let layout = self.reads.weather?;
        let object = self
            .peek_i32(self.base.checked_add(layout.singleton)?)
            .filter(|value| valid_runtime_pointer(*value))? as u32;
        if self.peek_i32(object)? as u32 != self.base.checked_add(layout.vtable_1)?
            || self.peek_i32(object.checked_add(8)?)? as u32
                != self.base.checked_add(layout.vtable_2)?
        {
            return None;
        }
        let precipitation = self.peek_i32(object.checked_add(WEATHER_PRECIPITATION)?)? as u32;
        let lightning_state = self
            .peek_bytes(self.base.checked_add(layout.lightning_state)?, 1)
            .and_then(|bytes| bytes.first().copied())
            .filter(|value| *value <= 1);
        let lightning_timer = self
            .peek_f32(self.base.checked_add(layout.lightning_timer)?)
            .filter(|value| value.is_finite());
        Some(WeatherState {
            object,
            precipitation,
            lightning_state,
            lightning_timer,
        })
    }

    /// LibraryBehaviour::technologyData is an array of four levels shared by all dwarves.
    pub fn read_library_levels(&self, address: u32) -> Option<[i32; 4]> {
        let (primary, secondary) = self.reads.library_types?;
        let matches = || {
            Some(
                self.peek_i32(address)? as u32 == self.base.checked_add(primary)?
                    && self.peek_i32(address.checked_add(280)?)? as u32
                        == self.base.checked_add(secondary)?,
            )
        };
        if !matches()? {
            return None;
        }
        let bytes = self.peek_bytes(address.checked_add(548)?, 16)?;
        let mut levels = [0; 4];
        for (i, level) in levels.iter_mut().enumerate() {
            *level = i32::from_le_bytes(bytes.get(i * 4..i * 4 + 4)?.try_into().ok()?);
            if !(0..=9999).contains(level) {
                return None;
            }
        }
        matches()?.then_some(levels)
    }

    // Money is a regular resource. Confirm its ID, name and two copies even if
    // the order changes with the selected scenario.
    pub fn read_money(&self) -> Option<u32> {
        self.money_record().map(|(_, count)| count)
    }

    pub(super) fn money_record(&self) -> Option<(u32, u32)> {
        let world = self.peek_i32(self.base.checked_add(self.reads.world)?)?;
        if !valid_runtime_pointer(world) {
            return None;
        }
        let start = self.peek_i32(world as u32 + item_offsets::ARR_START)? as u32;
        let end = self.peek_i32(world as u32 + item_offsets::ARR_END)? as u32;
        let span = end.checked_sub(start)?;
        let size = self.reads.resource_size;
        if !valid_runtime_pointer(start as i32)
            || !valid_runtime_pointer(end as i32)
            || size < item_offsets::NAME_EN + 24
            || span % size != 0
            || span / size > item_offsets::MAX_SLOTS
        {
            return None;
        }
        // The wallet must be unique. Avoid reading thousands of unrelated
        // external string buffers when a mod adds many materials.
        let count = span / size;
        let mut found = None;
        for first in (0..count).step_by(128) {
            let n = (count - first).min(128);
            let block = self.peek_bytes(start + first * size, (n * size) as usize);
            for i in 0..n {
                if let Some(data) = &block {
                    let offset = (i * size + item_offsets::NAME_EN) as usize;
                    let header = &data[offset..offset + 24];
                    let len = u32::from_le_bytes(header[16..20].try_into().ok()?);
                    let cap = u32::from_le_bytes(header[20..24].try_into().ok()?);
                    if cap != 0
                        && (len != 5 || (cap <= 15 && !header[..5].eq_ignore_ascii_case(b"money")))
                    {
                        continue;
                    }
                }
                let index = first + i;
                let slot = start + index * size;
                if !self.resource_name(slot).eq_ignore_ascii_case("money") {
                    continue;
                }
                if found.is_some()
                    || self.peek_i32(slot + item_offsets::RESOURCE_ID)? as u32 != index
                {
                    return None;
                }
                found = Some(slot);
            }
        }
        let slot = found?;
        let key = slot + self.reads.count_key;
        let first = self.peek_i32(slot + item_offsets::COUNT_DEC)? ^ self.peek_i32(key)?;
        let second = self.peek_i32(key + 4)? ^ self.peek_i32(key + 8)?;
        if self.peek_i32(self.base.checked_add(self.reads.world)?)? != world
            || self.peek_i32(world as u32 + item_offsets::ARR_START)? as u32 != start
            || self.peek_i32(world as u32 + item_offsets::ARR_END)? as u32 != end
        {
            return None;
        }
        (first == second && first >= 0).then_some((slot, first as u32))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeatherState {
    pub object: u32,
    pub precipitation: u32,
    pub lightning_state: Option<u8>,
    pub lightning_timer: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MockMemory, STEAM_27313933, STEAM_27408575, STEAM_27501645};
    struct Sample(MockMemory);
    impl MemorySource for Sample {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27313933)
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.0.read(addr, len)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("a read must not mutate the sample")
        }
    }
    const BASE: u32 = 0x400000;
    const WORLD: u32 = 0x200000;
    const START: u32 = 0x210000;
    const HIGH: u32 = 0x8800_0000;
    const WORKER: u32 = 0x9000_0000;

    #[test]
    fn unknown_build_does_not_inherit_an_unproven_layout() {
        let layout = ReadLayout::for_build(Some(STEAM_27501645 + 1));
        assert_eq!(layout.steam, Some(STEAM_27501645 + 1));
        assert_eq!(layout.world, UNVERIFIED_STEAM_OFFSET);
        assert_eq!(layout.game, UNVERIFIED_STEAM_OFFSET);
        assert_eq!(layout.workers, UNVERIFIED_STEAM_OFFSET);
        assert_eq!(layout.resource_size, UNVERIFIED_STEAM_OFFSET);
        assert_eq!(layout.library_types, None);
    }
    #[test]
    fn steam_27501645_uses_its_own_roots_and_types() {
        let layout = ReadLayout::for_build(Some(STEAM_27501645));
        assert_eq!(layout.steam, Some(STEAM_27501645));
        // Decimal section offsets from S_PUB32. Old roots are still in
        // range of the new image but no longer refer to the same objects.
        assert_eq!(layout.world, 0xdf3000 + 777888);
        assert_eq!(layout.game, 0xdf3000 + 640360);
        assert_eq!(layout.levels, 0xdf3000 + 640344);
        assert_eq!(layout.waves, 0xdf3000 + 661896);
        assert_eq!(layout.reciper, 0xdf3000 + 635752);
        assert_eq!(layout.daytime, 0xc33000 + 88224);
        assert_eq!(layout.resource_size, 664);
        let old = ReadLayout::for_build(Some(STEAM_27408575));
        assert_ne!(layout.world, old.world);
        assert_ne!(layout.workers, old.workers);
        assert_ne!(layout.library_types, old.library_types);
    }
    fn roster_sample(addresses: &[u32]) -> Sample {
        let layout = ReadLayout::for_build(Some(STEAM_27313933));
        let mut m = MockMemory::new();
        m.map(BASE + layout.workers, WORLD.to_le_bytes().to_vec());
        m.map(
            WORLD + dwarf_offsets::V1_VEC_START,
            HIGH.to_le_bytes().to_vec(),
        );
        m.map(
            WORLD + dwarf_offsets::V1_VEC_END,
            (HIGH + 4 * addresses.len() as u32).to_le_bytes().to_vec(),
        );
        if !addresses.is_empty() {
            m.map(
                HIGH,
                addresses.iter().flat_map(|p| p.to_le_bytes()).collect(),
            );
        }
        for worker in [WORKER, WORKER + 0x2000] {
            m.map(
                worker + dwarf_offsets::DWARF_X,
                123f32.to_le_bytes().to_vec(),
            );
            m.map(
                worker + dwarf_offsets::DWARF_Y,
                35f32.to_le_bytes().to_vec(),
            );
        }
        m.map(WORKER + layout.gender, 1i32.to_le_bytes().to_vec());
        Sample(m)
    }
    #[test]
    fn partial_roster_keeps_source_indices_and_counts_distinct_reasons() {
        let mut m = roster_sample(&[0, WORKER, WORKER, 0x40000, WORKER + 0x2000]);
        let mut g = Game::new(&mut m, BASE);
        let roster = g.read_dwarf_roster(None).unwrap();
        assert_eq!(
            (
                roster.invalid_entries,
                roster.invalid_positions,
                roster.invalid_attributes
            ),
            (2, 1, 1)
        );
        assert_eq!(roster.rows.len(), 1);
        assert_eq!(roster.rows[0].index, 1);
        assert_eq!(roster.rows[0].address, WORKER);
        assert_eq!(roster.rows[0].hp, None);
        assert!(g.read_dwarves(None).is_err());
    }
    #[test]
    fn high_address_roster_and_empty_list_are_distinct_from_read_failure() {
        let mut m = roster_sample(&[WORKER]);
        assert_eq!(Game::new(&mut m, BASE).read_dwarves(None).unwrap().len(), 1);
        let mut m = roster_sample(&[]);
        assert!(Game::new(&mut m, BASE)
            .read_dwarves(None)
            .unwrap()
            .is_empty());
        let mut m = roster_sample(&[WORKER]);
        m.0.write(WORLD + dwarf_offsets::V1_VEC_END, &(HIGH + 8).to_le_bytes())
            .unwrap();
        assert!(Game::new(&mut m, BASE).read_dwarf_roster(None).is_err());
    }
    #[test]
    fn same_length_roster_change_is_rejected() {
        struct Reordered(Sample, std::cell::Cell<bool>);
        impl MemorySource for Reordered {
            fn read_build(&self) -> Option<u32> {
                Some(STEAM_27313933)
            }
            fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
                if addr == HIGH && self.1.replace(true) {
                    return Ok((WORKER + 0x2000).to_le_bytes().to_vec());
                }
                self.0.read(addr, len)
            }
            fn write(&mut self, _addr: u32, _bytes: &[u8]) -> ctw_memory::Result<()> {
                panic!("read-only")
            }
        }
        let mut m = Reordered(roster_sample(&[WORKER]), std::cell::Cell::new(false));
        assert!(Game::new(&mut m, BASE)
            .read_dwarves(None)
            .unwrap_err()
            .contains("已变化"));
    }
    fn sample(bad_copy: bool, drift: bool) -> Sample {
        sample_at(START, bad_copy, drift)
    }
    fn sample_at(start: u32, bad_copy: bool, drift: bool) -> Sample {
        let layout = ReadLayout::for_build(Some(STEAM_27313933));
        let mut raw = MockMemory::new();
        raw.map(BASE + layout.world, WORLD.to_le_bytes().to_vec());
        raw.map(WORLD + 0x1c, start.to_le_bytes().to_vec());
        raw.map(
            WORLD + 0x20,
            (start + 2 * 0x298 + u32::from(drift))
                .to_le_bytes()
                .to_vec(),
        );
        for (idx, name) in ["mushroom-pies", "money"].iter().enumerate() {
            let mut data = vec![0; 0x298];
            data[0x5c..0x5c + name.len()].copy_from_slice(name.as_bytes());
            for (off, n) in [
                (0x50, idx as u32),
                (0x6c, name.len() as u32),
                (0x70, 15),
                (0x8c, 731 ^ 17),
                (0x1ec, 17),
                (0x1f0, 731 ^ 43),
                (0x1f4, 43 + u32::from(bad_copy)),
                (0x19c, 3),
                (0x1a0, 7),
            ] {
                data[off..off + 4].copy_from_slice(&n.to_le_bytes());
            }
            raw.map(start + idx as u32 * 0x298, data);
        }
        Sample(raw)
    }
    #[test]
    fn inventory_and_money_agree_across_signed_boundary_and_reject_unloaded_table() {
        let mut img = sample_at(0x7fff_ff00, false, false);
        let mut game = Game::new(&mut img, BASE);
        assert_eq!(game.read_items(None).unwrap()[1].qty, 731);
        assert_eq!(game.read_gold(None), Some(731));
        let mut img = sample(false, false);
        img.0.write(WORLD + 0x20, &START.to_le_bytes()).unwrap();
        let mut game = Game::new(&mut img, BASE);
        assert!(game.read_items(None).is_err());
        assert_eq!(game.read_gold(None), None);
    }
    #[test]
    fn money_cannot_survive_an_inflight_world_change() {
        struct Changed(Sample, std::cell::Cell<bool>);
        impl MemorySource for Changed {
            fn read_build(&self) -> Option<u32> {
                Some(STEAM_27313933)
            }
            fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
                if addr == WORLD + item_offsets::ARR_START && self.1.replace(true) {
                    return Ok((START + 0x298).to_le_bytes().to_vec());
                }
                self.0.read(addr, len)
            }
            fn write(&mut self, _addr: u32, _bytes: &[u8]) -> ctw_memory::Result<()> {
                panic!("read-only")
            }
        }
        let mut img = Changed(sample(false, false), std::cell::Cell::new(false));
        assert_eq!(Game::new(&mut img, BASE).read_gold(None), None);
    }
    #[test]
    fn steam_resources_use_new_stride_and_validate_money_by_name() {
        let mut img = sample(false, false);
        let mut game = Game::new(&mut img, BASE);
        let rows = game.read_items(None).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name_en, "mushroom-pies");
        assert_eq!(rows[1].slot, START + 0x298);
        assert_eq!(
            (rows[1].qty, rows[1].shop_qty, rows[1].shop_price),
            (731, 3, 7)
        );
        assert_eq!(game.read_gold(None), Some(731));
        assert_eq!(ReadLayout::for_build(None).resource_size, 0x290);
        assert_eq!(ReadLayout::for_build(None).world, item_offsets::V1_WORLD);
    }
    #[test]
    fn library_requires_both_type_ids_and_complete_levels() {
        let row = |other: u32, last: i32| {
            let mut bytes = vec![0u8; 576];
            bytes[..4].copy_from_slice(&(BASE + 0xc572f8).to_le_bytes());
            bytes[280..284].copy_from_slice(&(BASE + other).to_le_bytes());
            for (i, number) in [3, 5, 1, last].into_iter().enumerate() {
                bytes[548 + i * 4..552 + i * 4].copy_from_slice(&number.to_le_bytes());
            }
            bytes
        };
        let mut img = Sample(MockMemory::new());
        img.0.map(START, row(0xc57338, 0));
        img.0.map(START + 1000, row(0xc57330, 1));
        img.0.map(START + 2000, row(0xc57338, -1));
        img.0.map(START + 3000, row(0xc57338, 1)[..560].to_vec());
        img.0.map(START + 4000, row(0xc57338, 9999));
        img.0.map(START + 5000, row(0xc57338, 10000));
        let game = Game::new(&mut img, BASE);
        assert_eq!(game.read_library_levels(START), Some([3, 5, 1, 0]));
        assert_eq!(
            game.read_library_levels(START + 4000),
            Some([3, 5, 1, 9999])
        );
        assert_eq!(game.read_library_levels(START + 5000), None);
        for i in 1..=3 {
            assert_eq!(game.read_library_levels(START + 1000 * i), None);
        }
    }

    #[test]
    fn high_level_table_and_timer_remain_readable_above_two_gib() {
        let layout = ReadLayout::for_build(Some(STEAM_27313933));
        for table in [0x400000_u32, HIGH] {
            let mut sample = sample(false, false);
            for (address, value) in [
                (BASE + layout.levels, WORKER),
                (WORKER + offsets::XP_VALUE, 150),
                (WORKER + offsets::XP_LEVEL, 2),
                (WORKER + offsets::XP_TABLE, table),
                (table + 16, 100),
                (table + 28, 200),
                (BASE + layout.waves, HIGH + 0x1000),
                (HIGH + 0x1000 + offsets::V1_TIMER_PTR, 45.5f32.to_bits()),
            ] {
                sample.0.map(address, value.to_le_bytes().to_vec());
            }
            let mut game = Game::new(&mut sample, BASE);
            assert_eq!(game.read_xp(None), Some((150, 2, 200)));
            assert_eq!(game.read_xp_window(None), Some((150, 2, Some(100), 200)));
            assert_eq!(game.read_timer_seconds(None), Some(45.5));
        }
    }

    #[test]
    fn reject_bad_copy_and_misaligned_resource_table() {
        let mut invalid = sample(true, false);
        assert_eq!(Game::new(&mut invalid, BASE).read_gold(None), None);
        let mut invalid = sample(false, true);
        let mut game = Game::new(&mut invalid, BASE);
        assert!(game.read_items(None).is_err());
        assert_eq!(game.read_gold(None), None);
    }
}
