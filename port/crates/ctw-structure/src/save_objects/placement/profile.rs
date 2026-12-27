//! A one-tile sprite is not sufficient evidence. Every byte outside the
//! transform must also have the tested layout of that particular prototype.
use super::{Cursor, Object, Record, Result};

const STATE: &str = "来源对象的状态、尺寸或附加字段与已核对的单格记录不符";
pub(super) const TYPES: &[&str] = &["dragon_egg", "scroll_chest", "staging", "mana_expander"];

pub(super) fn check(raw: &[u8], o: &Object, r: &Record) -> Result<()> {
    if !TYPES.contains(&o.id.as_str()) {
        return Err("目前仅能另存龙蛋、卷轴宝箱、脚手架和魔法储存器的单格记录，其他类型请保留布局");
    }
    let p = &r.placement;
    if o.anchor().is_none() || p.related != u32::MAX || r.links.len() != 2 {
        return Err("移动、图外、有引用或附加行为的对象不能写入副本");
    }
    let mut c = Cursor {
        data: raw.get(..r.bytes.end).ok_or(STATE)?,
        pos: r.bytes.start,
    };
    if c.name(false, false)? != o.id || c.pos != r.links[0] || c.record_end(96)? != r.bytes.end {
        return Err(STATE);
    }
    // Preserve the whole egg state, including its current timer. There is
    // no evidence that initializing it to a fixed value would be correct.
    if o.id == "dragon_egg" && (!(-1.0..=600.0).contains(&c.float()?) || c.byte()? != 0) {
        return Err(STATE);
    }
    let field = if matches!(o.id.as_str(), "staging" | "mana_expander") {
        o.id.as_str()
    } else {
        ""
    };
    if c.byte()? != 0
        || c.float()? != -1.
        || c.name(true, false)? != field
        || c.byte()? != 0
        || c.number()? != u32::MAX
        || c.number()? != 0x7fff_ffff
        || c.pos != p.marker_at
        || c.take(8)? != o.marker.to_le_bytes()
        || c.take(4)? != [0, 0, 1, 1]
        || c.name(false, false)? != o.id
        || c.take(2)? != [0, 1]
        || c.number()? != 0
        || c.pos != p.rect_at
    {
        return Err(STATE);
    }
    let (x, y) = ((o.col * 60) as f32, (o.row * 60) as f32);
    for f in [x, y, x + 60., y + 60., 0.5, 0.5] {
        if c.float()? != f {
            return Err(STATE);
        }
    }
    if c.pos != p.serial_at
        || c.number()? != o.serial
        || c.number()? != u32::MAX
        || c.pos != p.centre_at
        || c.float()? != x + 30.
        || c.float()? != y + 30.
        || c.float()? != 0.
        || c.float()? != 1.
        || c.float()? != 1.
        || c.byte()? != 0
        || c.number()? != 0
        || c.take(3)? != [1, 1, 0]
        || c.number()? != 2
        || c.pos != r.links[1]
        || c.number()? as usize != r.bytes.end
        || c.pos != r.bytes.end
    {
        return Err(STATE);
    }
    Ok(())
}
