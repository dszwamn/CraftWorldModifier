use super::*;
use ctw_memory::{MemError, MockMemory};

const BASE: u32 = 0x600000;
const TILES: u32 = 0x20000000;

struct Snapshot {
    data: MockMemory,
    build: Option<u32>,
    writes: Vec<(u32, Vec<u8>)>,
    fail_after: bool,
}

impl MemorySource for Snapshot {
    fn read_build(&self) -> Option<u32> {
        self.build
    }
    fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        self.data.read(addr, len)
    }
    fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
        self.writes.push((addr, bytes.to_vec()));
        assert_eq!(addr, BASE + FLAG, "write outside the renderer");
        assert!(matches!(bytes, [0] | [1]));
        self.data.write(addr, bytes)?;
        if std::mem::take(&mut self.fail_after) {
            return Err(MemError::Io("late write failure".into()));
        }
        Ok(())
    }
}

fn snapshot() -> Snapshot {
    let mut data = MockMemory::new();
    for (offset, head, tail) in READERS {
        let mut bytes = head.to_vec();
        bytes.extend((BASE + FLAG).to_le_bytes());
        bytes.extend(*tail);
        data.map(BASE + offset, bytes);
    }
    data.map(BASE + FLAG - 1, vec![0x6d, 0, 0x33]);
    let mut cells = vec![0xa5; 32 * 4];
    for col in [0, 2, 3] {
        cells[col * 32 + 8] |= 2;
    }
    data.map(TILES, cells);
    Snapshot {
        data,
        build: Some(STEAM_27594712),
        writes: vec![],
        fail_after: false,
    }
}

#[test]
fn light_only_changes_one_byte_and_preserves_new_exploration() {
    let mut m = snapshot();
    let original = m.data.snapshot();
    assert_eq!(change(&mut m, BASE, false), Ok(0));
    assert_eq!(change(&mut m, BASE, true), Ok(1));
    assert_eq!(read(&m, BASE), Ok(true));
    assert_eq!(change(&mut m, BASE, true), Ok(0));
    assert_eq!(change(&mut m, BASE, false), Ok(1));
    assert_eq!(m.data.snapshot(), original);
    assert_eq!(
        m.writes,
        vec![(BASE + FLAG, vec![1]), (BASE + FLAG, vec![0])]
    );
    change(&mut m, BASE, true).unwrap();
    // A dwarf discovers one cell with the light on. Restoring an old fog
    // bitmap here would lose legitimate progress.
    m.data.write(TILES + 2 * 32 + 8, &[0xa5]).unwrap();
    let expected = m.read(TILES, 128).unwrap();
    assert_eq!(change(&mut m, BASE, false), Ok(1));
    assert_eq!(m.read(TILES, 128).unwrap(), expected);
    let hidden: Vec<_> = expected.chunks_exact(32).map(|t| t[8] & 2 != 0).collect();
    assert_eq!(hidden, [true, false, false, true]);
    assert_eq!(read(&m, BASE), Ok(false));
    assert_eq!(m.read(BASE + FLAG - 1, 3).unwrap(), vec![0x6d, 0, 0x33]);
}

#[test]
fn both_light_paths_and_both_colour_readers_must_agree() {
    for (offset, prefix, _) in READERS {
        for delta in [0, prefix.len() as u32, prefix.len() as u32 + 4] {
            let mut m = snapshot();
            let address = BASE + offset + delta;
            let prior = m.read(address, 1).unwrap();
            m.data.write(address, &[prior[0] ^ 1]).unwrap();
            assert!(read(&m, BASE).is_err());
            assert!(change(&mut m, BASE, true).is_err());
            assert!(m.writes.is_empty());
        }
    }
    let mut m = snapshot();
    m.data.write(BASE + FLAG, &[5]).unwrap();
    assert!(change(&mut m, BASE, false).is_err());
    m.data.write(BASE + FLAG, &[0]).unwrap();
    for version in [None, Some(ctw_memory::STEAM_27501645)] {
        m.build = version;
        assert!(change(&mut m, BASE, true).is_err());
    }
    assert!(m.writes.is_empty());
    let effect = crate::OTHER_FEATURE_PATCHES
        .into_iter()
        .find(|v| v.0 == KEY)
        .unwrap();
    assert!(effect.2.is_empty());
    assert!(super::super::resolve(BASE, Some(STEAM_27594712), effect).is_err());
    assert!(super::super::resolve(BASE, None, effect).is_err());
}

#[test]
fn failed_switch_rolls_back_and_an_existing_light_is_not_rewritten() {
    let mut m = snapshot();
    for (prior, target) in [(0, true), (1, false)] {
        m.data.write(BASE + FLAG, &[prior]).unwrap();
        let before = m.data.snapshot();
        m.fail_after = true;
        assert!(change(&mut m, BASE, target)
            .unwrap_err()
            .contains("恢复原状态"));
        assert_eq!(m.data.snapshot(), before);
        m.writes.clear();
        assert_eq!(change(&mut m, BASE, !target), Ok(0));
        assert!(m.writes.is_empty());
    }
}

#[test]
#[ignore = "Only reads the loaded game. Verifies that all four readers agree on this image."]
fn loaded_visibility_profile() {
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let flag = read(&p, base).unwrap();
    let (data, _, w, h, _, _) = crate::map_dimensions(&mut p, base).unwrap();
    let tiles = p.read(data, (w * h * 32) as usize).unwrap();
    let explored = tiles.chunks_exact(32).filter(|t| t[8] & 2 == 0).count();
    assert!(base + FLAG < data || base + FLAG >= data + (w * h * 32) as u32);
    let view = super::super::catalog();
    let row = view["features"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["key"] == KEY)
        .unwrap();
    assert_eq!(row["status"], if flag { "on" } else { "off" });
    assert_eq!(row["temporary"], true);
    assert_eq!(row["patch_count"], 0);
    eprintln!(
        "pid={} image={:?} active={flag} world={w}x{h} explored={explored} remaining={} readers={}",
        p.pid,
        p.read_build(),
        (w * h) as usize - explored,
        READERS.len()
    );
}

/// Hold the temporary display long enough to compare rendered frames. Only
/// invalidate the test tool's token. Never switch the player's actual save.
#[test]
#[ignore = "Opt-in visual and stale-session check, standalone process only"]
fn loaded_light_expires_on_session_change() {
    assert_eq!(
        std::env::var("CTW_TEST_TEMP_VISIBILITY").as_deref(),
        Ok("1")
    );
    let mut p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let owner = World::new(p.pid, crate::world_session::source(&mut p).unwrap()).unwrap();
    let dims = crate::map_dimensions(&mut p, base).unwrap();
    let flags = |m: &LiveProcess| {
        m.read(dims.0, (dims.2 * dims.3 * 32) as usize)
            .unwrap()
            .chunks_exact(32)
            .map(|tile| tile[8] & 2)
            .collect::<Vec<_>>()
    };
    let before = flags(&p);
    assert!(before.iter().all(|v| *v == 0));
    assert_eq!(read(&p, base), Ok(false));
    struct Cleanup;
    impl Drop for Cleanup {
        fn drop(&mut self) {
            on_exit();
        }
    }
    let _cleanup = Cleanup;
    let set = |on| EFFECTS.lock().unwrap().toggle(&owner, on);
    assert_eq!(set(true), Ok(1));
    assert_eq!(set(true), Ok(0));
    eprintln!("SCENE_ON: temporary light is visible; checking 16 refresh intervals");
    for _ in 0..16 {
        std::thread::sleep(Duration::from_millis(400));
        owner.check(&mut p).unwrap();
        assert_eq!(read(&p, base), Ok(true));
        assert_eq!(flags(&p), before);
    }
    {
        let mut state = EFFECTS.lock().unwrap();
        let token = &mut state.active.as_mut().unwrap().owner.token;
        let other = if token.starts_with('0') { "1" } else { "0" };
        token.replace_range(..1, other);
    }
    for _ in 0..30 {
        if !read(&p, base).unwrap() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(read(&p, base), Ok(false));
    assert!(EFFECTS.lock().unwrap().active.is_none());
    owner.check(&mut p).unwrap();
    assert_eq!(flags(&p), before);
    eprintln!("SCENE_OFF: automatic cleanup after a stale token, same world and {} exploration flags verified",before.len());
}
