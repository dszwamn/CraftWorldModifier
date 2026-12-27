//! Read-only check for Steam 27501645. Only the test instance sees candidate offsets.

use ctw_game::{valid_runtime_pointer, Game};
use ctw_memory::{LiveProcess, MemorySource};

const BUILD: u32 = 27_501_645;

#[test]
#[ignore = "requires Steam 27501645 with a loaded world"]
fn live_basics() {
    let mut process = LiveProcess::attach("CraftWorld.exe").unwrap();
    assert_eq!(process.read_only_build(), Some(BUILD));
    let base = process.base;
    let image = process.image_path();
    let header = process.read(base, 0x1000).unwrap();
    let word = |pos: usize| u16::from_le_bytes(header[pos..pos + 2].try_into().unwrap()) as usize;
    let dword = |pos: usize| u32::from_le_bytes(header[pos..pos + 4].try_into().unwrap());
    let pe = dword(0x3c) as usize;
    assert_eq!(&header[pe..pe + 4], b"PE\0\0");
    assert!(word(pe + 6) >= 3);
    let sections = pe + 24 + word(pe + 20);
    let rdata = dword(sections + 40 + 12);
    let data = dword(sections + 80 + 12);
    assert_eq!(&header[sections + 40..sections + 46], b".rdata");
    assert_eq!(&header[sections + 80..sections + 85], b".data");
    println!("base={base:#x} rdata={rdata:#x} data={data:#x}");
    let mut game = Game::new(&mut process, base);
    let roots = [777888, 640360, 640344, 661896].map(|offset| data + offset);
    for (rva, vt) in roots.into_iter().zip([365276, 171136, 119332, 250968]) {
        let p = game
            .peek_i32(base + rva)
            .filter(|v| valid_runtime_pointer(*v))
            .unwrap() as u32;
        let actual = game.peek_i32(p).unwrap() as u32;
        println!(
            "root={rva:#x} vtable={actual:#x} expected={:#x}",
            base + rdata + vt
        );
        assert_eq!(actual, base + rdata + vt);
    }
    [
        game.reads.world,
        game.reads.game,
        game.reads.levels,
        game.reads.waves,
    ] = roots;
    game.reads.resource_size = 664;
    game.reads.count_key = 0x1ec;
    let path = image.as_deref();
    let gold = game.read_gold(path);
    let mana = game.read_mana_pair(path);
    let xp = game.read_xp_window(path);
    let timer = game.read_timer_seconds(path);
    println!("gold={gold:?} mana={mana:?} xp={xp:?} timer={timer:?}");
    assert!(gold.is_some() && mana.is_some() && xp.is_some() && timer.is_some());
}
