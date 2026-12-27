//! Read-only binding for Steam 27594712. The pet list itself is never used to
//! choose a save. The list may have changed completely since the last save.
use super::{file_modified_ms, record, save_map, Path, PathBuf, Result, SaveFile, Value};
use crate::{map_dimensions, map_source_unchanged, runtime_checks, world_session};
use ctw_memory::MemorySource;
#[cfg(test)]
use ctw_memory::STEAM_27594712;
use ctw_structure::save_map::{decode, SaveMap};

const CHANGED: &str = "当前世界或槽位已变化，请刷新宠物列表";
const UNBOUND: &str = "无法确认本局的槽位和世界编号";
const NO_FILE: &str = "未读到本世界的完整存档，请等游戏保存后再查看";
const DIFFERENT: &str = "存档地形与本局无法核对，请等游戏保存后再查看";

use crate::active_profile::Profile;

impl Profile {
    fn file(&self, root: &Path) -> Result<SaveFile> {
        // Only the local profile used by the game. A Steam mirror, backup or
        // another sub-world is never a fallback, even if its roster is exact.
        let path = save_map::grid_file(
            &[root.to_owned()],
            root.to_str().ok_or(UNBOUND)?,
            &format!("slot{}", self.slot),
            &format!("game{}.sav", self.game),
        )
        .map_err(|_| NO_FILE)?;
        let meta = std::fs::symlink_metadata(&path).map_err(|_| NO_FILE)?;
        Ok(SaveFile {
            path,
            size: meta.len(),
            modified: file_modified_ms(&meta),
        })
    }
}

// A slot can be reused for a new campaign of exactly the same size. Compare
// both layers across the map, excluding shared empty sky from the evidence.
fn terrain_matches(map: &SaveMap, front: &[i64], inner: &[i64]) -> bool {
    if map.tiles.len() != front.len() || front.len() != inner.len() {
        return false;
    }
    let mut compared = 0;
    let mut matched = 0;
    let mut distinct = std::collections::BTreeSet::new();
    for ((&saved, &a), &b) in map.tiles.iter().zip(front).zip(inner) {
        let live = (a as u16, b as u16);
        if live == saved && saved == (u16::MAX, u16::MAX) {
            continue;
        }
        compared += 1;
        if live == saved {
            matched += 1;
            if distinct.len() < 3 {
                distinct.insert(saved);
            }
        }
    }
    matched >= 16 && distinct.len() >= 3 && matched * 10 > compared * 9
}

fn read(
    p: &mut impl MemorySource,
    pid: u32,
    base: u32,
    root: &Path,
    known: Option<&str>,
    expected_pid: Option<u32>,
    expected_world: Option<&str>,
) -> Result<Value> {
    let profile = Profile::read(p, base)?;
    let dims = map_dimensions(p, base)?;
    let world = world_session::identity(pid, base, dims);
    // Standalone readers may ask for the current snapshot without supplying
    // either field. A panel receipt must match both, never just the PID.
    if (expected_pid.is_some() || expected_world.is_some())
        && (expected_pid != Some(pid) || expected_world != Some(world.as_str()))
    {
        return Err(CHANGED.into());
    }
    let file = profile.file(root)?;
    let raw = file.bytes().map_err(|_| NO_FILE)?;
    let map = decode(&raw).map_err(|_| NO_FILE)?;
    if (map.width, map.height) != (dims.2 as usize, dims.3 as usize) {
        return Err(DIFFERENT.into());
    }
    let layers = runtime_checks::read_layers(p, base, dims)?;
    if !terrain_matches(&map, &layers.front, &layers.w2) {
        return Err(DIFFERENT.into());
    }
    let reply = record(&file, &raw, known, Some((pid, &world)))?;
    // Recheck bytes on cache hits too: an autosave can replace a file without
    // changing its size or its millisecond timestamp.
    if profile.file(root)? != file || file.bytes().map_err(|_| NO_FILE)? != raw {
        return Err("自动存档正在更新，请稍后重试".into());
    }
    if !map_source_unchanged(p, base, dims) || Profile::read(p, base)? != profile {
        return Err(CHANGED.into());
    }
    Ok(reply)
}

fn profile_root() -> Result<PathBuf> {
    let appdata = PathBuf::from(std::env::var("APPDATA").map_err(|_| UNBOUND)?);
    if !appdata.is_absolute() {
        return Err(UNBOUND.into());
    }
    // test_saves::capture preserves the original root index. An isolated
    // desktop run must not silently escape its staged copy to the real files.
    #[cfg(all(test, windows))]
    if crate::test_saves::current().is_some()
        || crate::desktop_read_test::ISOLATED_SAVES.get().is_some()
    {
        return crate::save_roots()
            .into_iter()
            .find(|root| root.ends_with("source-0/saves"))
            .ok_or_else(|| NO_FILE.into());
    }
    Ok(appdata.join("dekovir").join("CraftTheWorld").join("saves"))
}

/// Appearance is only a display hint from the last verified save. It never
/// confers ownership, a runtime capability or permission to edit an object.
pub(crate) struct SavedLook {
    pub anchor: ctw_structure::save_objects::Object,
    pub state: u8,
    pub region_known: bool,
}

/// Read only the fauna key of a supported, terrain-matched save. Never use
/// the slot browser's "latest" entry or interpret stored text as a path.
/// This is a negative filter, not a species definition or a write capability.
pub(crate) fn saved_fauna_hint(
    p: &mut ctw_memory::LiveProcess,
    dims: crate::MapDimensions,
    layers: &runtime_checks::Layers,
) -> Option<String> {
    let base = p.base;
    let root = profile_root().ok()?;
    let profile = Profile::read(p, base).ok()?;
    let file = profile.file(&root).ok()?;
    let raw = file.bytes().ok()?;
    let key = header_fauna(&raw)?;
    let map = decode(&raw).ok()?;
    if (map.width, map.height) != (dims.2 as usize, dims.3 as usize)
        || !terrain_matches(&map, &layers.front, &layers.w2)
        || profile.file(&root).ok()? != file
        || file.bytes().ok()? != raw
        || !map_source_unchanged(p, base, dims)
        || Profile::read(p, base).ok()? != profile
    {
        return None;
    }
    Some(key.to_owned())
}

fn header_fauna(raw: &[u8]) -> Option<&str> {
    fn string<'a>(rest: &mut &'a [u8]) -> Option<&'a str> {
        let length = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
        if !(1..=256).contains(&length) {
            return None;
        }
        let field = rest.get(4..4 + length)?.strip_suffix(&[0])?;
        if field.contains(&0) {
            return None;
        }
        *rest = rest.get(4 + length..)?;
        std::str::from_utf8(field).ok()
    }
    let fixed = match u32::from_le_bytes(raw.get(..4)?.try_into().ok()?) {
        0x277 => 170,
        0x26d => 174,
        _ => return None,
    };
    let mut data = raw.get(12..)?;
    let level = string(&mut data)?;
    if !level.ends_with(".xml") {
        return None;
    }
    data = data.get(fixed..)?;
    // Planet, generation template, size, climate, landscape, humidity,
    // localized display title, fauna. These often differ in custom worlds.
    for _ in 0..7 {
        string(&mut data)?;
    }
    let key = string(&mut data)?;
    (!key.is_empty()
        && key.len() <= 64
        && key
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
    .then_some(key)
}

#[test]
fn fauna_uses_the_length_prefixed_field_not_the_slot_description() {
    for (version, padding) in [(0x277u32, 170), (0x26d, 174)] {
        let text = |s: &str| {
            let mut v = ((s.len() + 1) as u32).to_le_bytes().to_vec();
            v.extend_from_slice(s.as_bytes());
            v.push(0);
            v
        };
        let mut data = version.to_le_bytes().to_vec();
        data.extend_from_slice(&[0; 8]);
        data.extend(text("mods/pack/levels/insane_cold.xml"));
        data.resize(data.len() + padding, 0);
        for s in [
            "usual_medium",
            "usual_medium",
            "small",
            "normal",
            "hills",
            "normal",
            "原始森林",
        ] {
            data.extend(text(s));
        }
        for bad in ["", "bad/id", "ALL", "normal\0all", "../../snow"] {
            let mut sample = data.clone();
            sample.extend(text(bad));
            assert!(header_fauna(&sample).is_none());
        }
        data.extend(text("insane_cold"));
        assert_eq!(header_fauna(&data), Some("insane_cold"));
        for i in 0..data.len() {
            assert!(header_fauna(&data[..i]).is_none());
        }
        data[0] = 0;
        assert!(header_fauna(&data).is_none());
    }
}

fn tower_region(raw: &[u8]) -> Option<u8> {
    // A fixed header field in the two vanilla levels. Never use a string
    // from the save as a path, or infer the biome from a few snow blocks.
    match raw.get(12..29)? {
        b"\x0d\0\0\0levels/1.xml\0" => Some(0),
        b"\x0d\0\0\0levels/2.xml\0" => Some(16),
        _ => None,
    }
}

pub(crate) fn scene_looks(
    p: &mut ctw_memory::LiveProcess,
    dims: crate::MapDimensions,
) -> Option<Vec<SavedLook>> {
    let base = p.base;
    let root = profile_root().ok()?;
    let profile = Profile::read(p, base).ok()?;
    let file = profile.file(&root).ok()?;
    let raw = file.bytes().ok()?;
    let (map, entries) = ctw_structure::save_objects::scene_parts(&raw).ok()?;
    if entries.is_empty() || (map.width, map.height) != (dims.2 as usize, dims.3 as usize) {
        return None;
    }
    let layers = runtime_checks::read_layers(p, base, dims).ok()?;
    if !terrain_matches(&map, &layers.front, &layers.w2)
        || profile.file(&root).ok()? != file
        || file.bytes().ok()? != raw
        || !map_source_unchanged(p, base, dims)
        || Profile::read(p, base).ok()? != profile
    {
        return None;
    }
    let region = tower_region(&raw);
    Some(
        entries
            .into_iter()
            .filter_map(|(anchor, look)| {
                use ctw_structure::save_objects::SceneParts;
                let state = match look {
                    SceneParts::Lighthouse(look) => {
                        let [base, mid, top] = look.built.map(u8::from);
                        let parts = base | (mid << 1) | (top << 2);
                        if look.lit && parts != 7 {
                            return None;
                        }
                        parts | (u8::from(look.lit) << 3) | region.unwrap_or_default()
                    }
                    SceneParts::MatureDragonEgg => 3,
                    SceneParts::LevelPortal(parts) => parts
                        .into_iter()
                        .enumerate()
                        .fold(0u8, |bits, (i, b)| bits | (u8::from(b) << i)),
                };
                Some(SavedLook {
                    anchor,
                    state,
                    region_known: region.is_some(),
                })
            })
            .collect(),
    )
}

pub(super) fn current(
    known: Option<&str>,
    expected_pid: Option<u32>,
    expected_world: Option<&str>,
) -> Result<Value> {
    let root = profile_root()?;
    let mut p = ctw_memory::LiveProcess::attach(crate::GAME_EXE).map_err(|_| "请先进入游戏世界")?;
    let (pid, base) = (p.pid, p.base);
    read(
        &mut p,
        pid,
        base,
        &root,
        known,
        expected_pid,
        expected_world,
    )
}

// Feed the same historical in-memory terrain to each stage. No process or
// production save root is opened by the sample replay.
#[cfg(test)]
pub(super) fn replay(root: &Path, known: Option<&str>) -> Result<Value> {
    let bytes = std::fs::read(
        root.parent()
            .unwrap()
            .join("before-pet-pair/slot6/game1.sav"),
    )
    .map_err(|_| NO_FILE)?;
    let mut p = tests::sample(&decode(&bytes)?, 5, 1);
    read(&mut p, 123, tests::BASE, root, known, None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;
    use std::cell::Cell;
    use std::fs;

    pub(super) const BASE: u32 = 0x400000;
    const PROFILE: u32 = 0x220000;
    const BLOCKS: u32 = 0x90000000;
    const WORLD: u32 = 0x240000;

    pub(super) struct Sample {
        memory: MockMemory,
        build: u32,
        switch: bool,
        reads: Cell<usize>,
    }
    impl MemorySource for Sample {
        fn read_build(&self) -> Option<u32> {
            Some(self.build)
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            let mut data = self.memory.read(addr, len)?;
            if addr == PROFILE && len == 24 {
                self.reads.set(self.reads.get() + 1);
                if self.switch && self.reads.get() > 1 {
                    data[20..24].copy_from_slice(&4u32.to_le_bytes());
                }
            }
            Ok(data)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("play records are read-only")
        }
    }

    pub(super) fn sample(map: &SaveMap, slot: u32, game: u32) -> Sample {
        let mut memory = MockMemory::new();
        let layout = ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27594712));
        let context = 0x350000;
        for (at, value) in [
            (BASE + 0xe90ad4, PROFILE),
            (BASE + layout.world, WORLD),
            (BASE + layout.game, context),
            (context + 0x30, WORLD),
            (WORLD + layout.blocks, BLOCKS),
            (WORLD + layout.size, map.width as u32),
            (WORLD + layout.size + 4, map.height as u32),
            (WORLD + 0x488, 60),
        ] {
            memory.map(at, value.to_le_bytes().to_vec());
        }
        let data = [BASE + 0xc7878c, 0, BASE + 0xc78794, slot, 0, game];
        memory.map(
            PROFILE,
            data.into_iter().flat_map(u32::to_le_bytes).collect(),
        );
        let mut cells = vec![0; map.tiles.len() * 32];
        for (cell, (a, b)) in cells.chunks_exact_mut(32).zip(&map.tiles) {
            cell[..2].copy_from_slice(&a.to_le_bytes());
            cell[2..4].copy_from_slice(&b.to_le_bytes());
        }
        memory.map(BLOCKS, cells);
        Sample {
            memory,
            build: STEAM_27594712,
            switch: false,
            reads: Cell::new(0),
        }
    }

    fn terrain() -> SaveMap {
        SaveMap {
            width: 10,
            height: 10,
            names: Default::default(),
            tiles: (0..100).map(|i| (i % 4, i % 7)).collect(),
        }
    }

    #[test]
    fn checked_slot_ignores_other_world_newer_file_and_backup() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        let dir = root.join("slot2");
        fs::create_dir(&dir).unwrap();
        let p = sample(&terrain(), 1, 3);
        let profile = Profile::read(&p, BASE).unwrap();
        assert_eq!((profile.slot, profile.game), (2, 3));
        for name in ["game1.sav", "game2.sav", "game3.sav.bak"] {
            fs::write(dir.join(name), b"unrelated file").unwrap();
        }
        assert!(profile.file(root).is_err());
        let selected = dir.join("game3.sav");
        let file = fs::File::create(&selected).unwrap();
        file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(180))
            .unwrap();
        assert_eq!(profile.file(root).unwrap().path, selected);
        assert!(profile.file(root).unwrap().bytes().is_err());
    }

    #[test]
    fn invalid_build_profile_or_panel_identity_cannot_bind() {
        let map = terrain();
        for (slot, game) in [(999, 1), (0, 0), (0, 5)] {
            assert!(Profile::read(&sample(&map, slot, game), BASE).is_err());
        }
        let mut p = sample(&map, 0, 1);
        p.build = ctw_memory::STEAM_27501645;
        assert!(Profile::read(&p, BASE).is_err());
        p.build = STEAM_27594712;
        let dims = map_dimensions(&mut p, BASE).unwrap();
        let token = world_session::identity(123, BASE, dims);
        for (pid, world) in [
            (Some(124), Some(token.as_str())),
            (Some(123), Some("other")),
            (Some(123), None),
            (None, Some(token.as_str())),
        ] {
            assert_eq!(
                read(&mut p, 123, BASE, Path::new(""), None, pid, world).unwrap_err(),
                CHANGED
            );
        }
        for offset in [0, 8] {
            let mut p = sample(&map, 0, 1);
            p.memory.write(PROFILE + offset, &[0; 4]).unwrap();
            assert!(Profile::read(&p, BASE).is_err());
        }
    }

    #[test]
    fn matching_requires_informative_pairs_beyond_dimensions_and_empty_sky() {
        let mut map = terrain();
        let (mut front, inner): (Vec<_>, Vec<_>) = map
            .tiles
            .iter()
            .map(|&(a, b)| (i64::from(a), i64::from(b)))
            .unzip();
        front[0] = 77;
        assert!(terrain_matches(&map, &front, &inner));
        assert!(!terrain_matches(&map, &front, &inner[1..]));
        assert!(!terrain_matches(&map, &front, &vec![99; 100]));
        map.tiles[10..].fill((u16::MAX, u16::MAX));
        front[10..].fill(65535);
        let mut inner = inner;
        inner[10..].fill(65535);
        assert!(!terrain_matches(&map, &front, &inner));
        map.tiles.fill((1, 1));
        assert!(!terrain_matches(&map, &[1; 100], &[1; 100]));
    }

    #[test]
    #[ignore = "optional CTW_PLAY_RECORD_SAMPLES, no live process"]
    fn cache_cannot_hide_slot_switch_or_reused_world() {
        let root = PathBuf::from(std::env::var_os("CTW_PLAY_RECORD_SAMPLES").unwrap())
            .join("after-pet-replenish");
        let raw = fs::read(root.join("slot6/game1.sav")).unwrap();
        let mut map = decode(&raw).unwrap();
        let mut p = sample(&map, 5, 1);
        let token = world_session::identity(123, BASE, map_dimensions(&mut p, BASE).unwrap());
        let file = read(&mut p, 123, BASE, &root, None, Some(123), Some(&token)).unwrap();
        let tag = file["tag"].as_str();
        assert_eq!(file["world_session"], token);
        assert_eq!(file["pid"], 123);
        let reopened = read(&mut p, 456, BASE, &root, tag, None, None).unwrap();
        assert_eq!(reopened["unchanged"], false);
        assert_eq!(reopened["data"], file["data"]);
        assert_ne!(reopened["tag"], file["tag"]);
        let mut switched = sample(&map, 5, 1);
        switched.switch = true;
        assert_eq!(
            read(&mut switched, 123, BASE, &root, tag, None, None).unwrap_err(),
            CHANGED
        );
        map.tiles.fill((u16::MAX, u16::MAX));
        let mut replaced = sample(&map, 5, 1);
        assert_eq!(
            read(&mut replaced, 123, BASE, &root, tag, None, None).unwrap_err(),
            DIFFERENT
        );
    }
}
