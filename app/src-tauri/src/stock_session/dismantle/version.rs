// Steam 27594712. Verify the entire original routines, including the
// shape of the per-recipe output slots. Normalize only PE relocations.
use super::*;
pub(in crate::stock_session::dismantle) const BACK: u32 = 0x361d60;
pub(in crate::stock_session::dismantle) const CAN: u32 = 0x361f90;
pub(in crate::stock_session::dismantle) const GET: u32 = 0x8998e0;
pub(in crate::stock_session::dismantle) const CHANGE: u32 = 0x8867b0;
pub(in crate::stock_session::dismantle) const FIND: u32 = 0x35b140;
pub(in crate::stock_session::dismantle) const QTY: u32 = 0x35b600;
pub(in crate::stock_session::dismantle) const CHECK: u32 = 0x35ae60;
pub(in crate::stock_session::dismantle) const CREATIVE: u32 = 0x77ff00;
const ENTRIES: &[(u32, usize, &[usize], &str)] = &[
    (
        BACK,
        560,
        &[6, 24, 50, 205, 213, 221, 421, 462, 481],
        "28d492da6d9298525827b6306750dc73afb4164ee084518d4475c279704edf70",
    ),
    (
        CAN,
        112,
        &[],
        "bae8b6ac1e9bddbbbe4af4c056d2411487948bcd0f0a0ab6b731d83dd72a8ece",
    ),
    (
        GET,
        80,
        &[],
        "2c3659b9c7f2c314ab4cfd7154bfb633c672e1d69e39bbe30622634002a91ae9",
    ),
    (
        CHANGE,
        1712,
        &[
            6, 24, 383, 399, 422, 516, 621, 640, 671, 682, 690, 699, 706, 714, 722, 728, 744, 757,
            770, 786, 809, 840, 875, 903, 936, 951, 991, 1089, 1223, 1233, 1238, 1247, 1271, 1322,
            1363, 1385, 1391, 1422, 1470, 1497,
        ],
        "add41392cbf325c2984957679fa66f9596d3aa4ebbdf54d63203eb05467b15d0",
    ),
    (
        FIND,
        64,
        &[10],
        "a2001b3001a644db47afec7543c700f96e17f97b65772c70bfd4f96ed3995c78",
    ),
    (
        QTY,
        256,
        &[33, 42, 69],
        "f6f3955830000640c38907bea2808e1da7e03b94fbb3ea1b87aca0295e6b892b",
    ),
    (
        CHECK,
        224,
        &[11],
        "40db201fef0a1567203c0c08f4688ef9525ad3d8b64d2b730b4df262f2df25e7",
    ),
    (
        CREATIVE,
        48,
        &[2, 10],
        "395e7afbe3903d3c92fafe188d7cbf5da11ce9557c5012bb8ae1ab526bc6f72f",
    ),
];

pub(super) fn validate(p: &LiveProcess) -> Result<()> {
    if p.read_only_build() != Some(ctw_memory::STEAM_27594712) {
        return Err("此版本尚未匹配原版分解规则".into());
    }
    let off = p.base.wrapping_sub(0x400000);
    for &(rva, len, relocs, wanted) in ENTRIES {
        let mut raw = read(p, p.base.checked_add(rva).ok_or("当前版本位置无效")?, len)?;
        for &i in relocs {
            let original = word(&raw, i).wrapping_sub(off);
            raw[i..i + 4].copy_from_slice(&original.to_le_bytes());
        }
        if crate::save_snapshots::digest(&raw) != wanted {
            return Err("当前游戏的分解入口有变化，未提交操作".into());
        }
    }
    Ok(())
}
