use crate::Game;
use ctw_memory::MemorySource;

/// `World::UnderRoom` 向量里的一个房间记录。
#[derive(Debug, Clone, PartialEq)]
pub struct RoomRow {
    pub record_index: u32,
    pub native_type: u32,
    pub anchor_col: f32,
    pub anchor_row: f32,
    pub span_width: f32,
    pub span_height: f32,
    /// 记录自身地址（诊断用）。
    pub address: u32,
    /// 左上角格坐标。
    pub col: i32,
    pub row: i32,
    pub width: i32,
    pub height: i32,
    /// 原生中心点（浮点原值，四舍五入后的整数）。
    pub center_col: i32,
    pub center_row: i32,
    /// +0x30 的已发现字节。
    pub opened: bool,
    /// 边界来源："native-room-float-bounds" 或 "native-room-centre-size"。
    pub bounds_source: &'static str,
}

/// UnderRoom 向量的偏移。来源：Python `_read_native_room_records`。
pub mod room_offsets {
    /// UnderRoom 向量首尾在 World 里的偏移。
    pub const ROOM_BEGIN: u32 = 0x310;
    pub const ROOM_END: u32 = 0x314;
    /// 记录步长。
    pub const RECORD_SIZE: u32 = 0x34;
    /// 上限（Python 用 span > 0x34 * 2048 判废）。
    pub const MAX_RECORDS: u32 = 2048;
    /// 记录内的字段偏移。
    pub const CENTRE_FLOATS: u32 = 0x04;
    pub const BOUNDS_FLOATS: u32 = 0x14;
    pub const OPENED_BYTE: u32 = 0x30;
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// 读 `World::UnderRoom` 向量，返回当前存档里真实存在的房间记录（只读）。
    ///
    /// 不碰地图方块。`+0x30` 只是「已发现」字节，**不是删除标记**；
    /// 房间是否还存在要靠这份向量本身判断。
    ///
    /// `map_width` / `map_height` 用于校验坐标落在当前地图内。
    pub fn scan_rooms(&mut self, map_width: i32, map_height: i32) -> Result<Vec<RoomRow>, String> {
        let source = self
            .base
            .checked_add(self.reads.world)
            .ok_or("世界来源无效")?;
        let world = self
            .peek_i32(source)
            .filter(|p| crate::valid_runtime_pointer(*p))
            .ok_or("世界对象未加载")? as u32;
        let header = || -> Result<(u32, u32), String> {
            let begin = self
                .peek_i32(world + room_offsets::ROOM_BEGIN)
                .ok_or("房间列表起点不可读")?;
            let end = self
                .peek_i32(world + room_offsets::ROOM_END)
                .ok_or("房间列表终点不可读")?;
            Ok((begin as u32, end as u32))
        };
        let (begin, end) = header()?;
        let span = end.checked_sub(begin).ok_or("房间列表范围反向")?;
        if (begin != 0 || end != 0)
            && (!crate::valid_runtime_pointer(begin as i32)
                || !crate::valid_runtime_pointer(end as i32))
            || span > room_offsets::RECORD_SIZE * room_offsets::MAX_RECORDS
            || span % room_offsets::RECORD_SIZE != 0
        {
            return Err(format!("房间向量边界无效（span 0x{span:X}）"));
        }
        let count = span / room_offsets::RECORD_SIZE;
        let raw = if span == 0 {
            Vec::new()
        } else {
            self.peek_bytes(begin, span as usize)
                .filter(|b| b.len() == span as usize)
                .ok_or("房间列表读取不完整")?
        };
        if header()? != (begin, end) || self.peek_i32(source) != Some(world as i32) {
            return Err("读取期间房间列表或世界已变化，请刷新".into());
        }
        let read_f32 = |offset: usize| -> f32 {
            f32::from_le_bytes([
                raw[offset],
                raw[offset + 1],
                raw[offset + 2],
                raw[offset + 3],
            ])
        };
        let mut rows: Vec<RoomRow> = Vec::new();
        for index in 0..count {
            let offset = (index * room_offsets::RECORD_SIZE) as usize;
            let base = offset + room_offsets::CENTRE_FLOATS as usize;
            if base + 16 > raw.len() {
                break;
            }
            let col_f = read_f32(base);
            let row_f = read_f32(base + 4);
            let width_f = read_f32(base + 8);
            let height_f = read_f32(base + 12);
            if !(col_f.is_finite()
                && row_f.is_finite()
                && width_f.is_finite()
                && height_f.is_finite())
            {
                continue;
            }
            let center_col = col_f.round_ties_even() as i32;
            let center_row = row_f.round_ties_even() as i32;
            let width = width_f.round_ties_even() as i32;
            let height = height_f.round_ties_even() as i32;
            if !(0 <= center_col
                && center_col < map_width
                && 0 <= center_row
                && center_row < map_height
                && (1..=400).contains(&width)
                && (1..=400).contains(&height))
            {
                continue;
            }
            let mut col = center_col - width / 2;
            let mut row = center_row - height / 2;
            let mut bounds_source = "native-room-centre-size";
            // 第二套独立的边界表示：只有和原生宽高一致时才采用。
            let bounds_at = offset + room_offsets::BOUNDS_FLOATS as usize;
            if bounds_at + 16 <= raw.len() {
                let left_f = read_f32(bounds_at);
                let top_f = read_f32(bounds_at + 4);
                let right_f = read_f32(bounds_at + 8);
                let bottom_f = read_f32(bounds_at + 12);
                if left_f.is_finite()
                    && top_f.is_finite()
                    && right_f.is_finite()
                    && bottom_f.is_finite()
                {
                    // Python converts the stored f32 to f64 before subtracting epsilon.
                    let bound_col = (f64::from(left_f) - 1e-5).ceil();
                    let bound_row = (f64::from(top_f) - 1e-5).ceil();
                    let bound_right = (f64::from(right_f) - 1e-5).ceil();
                    let bound_bottom = (f64::from(bottom_f) - 1e-5).ceil();
                    if bound_right - bound_col == f64::from(width)
                        && bound_bottom - bound_row == f64::from(height)
                    {
                        if bound_col < f64::from(i32::MIN)
                            || bound_col > f64::from(i32::MAX)
                            || bound_row < f64::from(i32::MIN)
                            || bound_row > f64::from(i32::MAX)
                        {
                            continue;
                        }
                        col = bound_col as i32;
                        row = bound_row as i32;
                        bounds_source = "native-room-float-bounds";
                    }
                }
            }
            if col < 0
                || row < 0
                || i64::from(col) + i64::from(width) > i64::from(map_width)
                || i64::from(row) + i64::from(height) > i64::from(map_height)
            {
                continue;
            }
            let opened_at = offset + room_offsets::OPENED_BYTE as usize;
            let opened = raw.get(opened_at).copied().unwrap_or(0) != 0;
            rows.push(RoomRow {
                record_index: index,
                native_type: u32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap()),
                anchor_col: col_f,
                anchor_row: row_f,
                span_width: width_f,
                span_height: height_f,
                address: begin.wrapping_add(offset as u32),
                col,
                row,
                width,
                height,
                center_col,
                center_row,
                opened,
                bounds_source,
            });
        }
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::Game;
    use ctw_memory::MockMemory;
    use std::path::PathBuf;

    #[test]
    fn distinguish_an_empty_registration_from_missing_or_unstable_data() {
        let base = 0x100000u32;
        let world = 0x200000u32;
        let start = 0x83000000u32;
        let mut m = MockMemory::new();
        m.map(
            base + crate::item_offsets::V1_WORLD,
            world.to_le_bytes().to_vec(),
        );
        assert!(Game::new(&mut m, base).scan_rooms(230, 100).is_err());
        m.map(
            world + super::room_offsets::ROOM_BEGIN,
            start.to_le_bytes().to_vec(),
        );
        assert!(Game::new(&mut m, base).scan_rooms(230, 100).is_err());
        m.map(
            world + super::room_offsets::ROOM_END,
            start.to_le_bytes().to_vec(),
        );
        assert!(Game::new(&mut m, base)
            .scan_rooms(230, 100)
            .unwrap()
            .is_empty());
        struct Reload(MockMemory, std::cell::Cell<bool>);
        impl ctw_memory::MemorySource for Reload {
            fn read(&self, addr: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
                if addr == 0x200000 + super::room_offsets::ROOM_END && self.1.replace(true) {
                    return Ok(0x83000034u32.to_le_bytes().to_vec());
                }
                self.0.read(addr, n)
            }
            fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
                panic!("read-only scan")
            }
        }
        let mut moved = Reload(m, std::cell::Cell::new(false));
        assert!(Game::new(&mut moved, base).scan_rooms(230, 100).is_err());
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn captured_room_vector_preserves_native_indices_and_centres() {
        let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/research/portal-clean-room-20261026/reentry-20261026/underroom_records.bin");
        let rooms = std::fs::read(fixture).unwrap();
        assert_eq!(rooms.len(), 9 * 0x34);
        let base = 0x100000u32;
        let world = 0x200000u32;
        let begin = 0x300000u32;
        let mut memory = MockMemory::new();
        memory.map(
            base + crate::item_offsets::V1_WORLD,
            world.to_le_bytes().to_vec(),
        );
        let mut world_bytes = vec![0; 0x318];
        world_bytes[0x310..0x314].copy_from_slice(&begin.to_le_bytes());
        world_bytes[0x314..0x318].copy_from_slice(&(begin + rooms.len() as u32).to_le_bytes());
        memory.map(world, world_bytes);
        memory.map(begin, rooms);
        let rows = Game::new(&mut memory, base).scan_rooms(230, 100).unwrap();
        assert_eq!(rows.len(), 9);
        let last = &rows[8];
        assert_eq!(last.record_index, 8);
        assert_eq!(
            (last.center_col, last.center_row, last.width, last.height),
            (115, 72, 17, 13)
        );
        assert!(rows[2].opened);
    }

    #[test]
    fn room_rounding_and_float_bounds_follow_python() {
        let base = 0x100000u32;
        let world = 0x200000u32;
        let begin = 0x300000u32;
        let mut raw = vec![0u8; 4 * 0x34];
        let mut put = |record: usize, offset: usize, value: f32| {
            let start = record * 0x34 + offset;
            raw[start..start + 4].copy_from_slice(&value.to_le_bytes());
        };
        for (offset, value) in [(4, 10.5), (8, 11.5), (12, 4.5), (16, 6.5)] {
            put(0, offset, value);
        }
        for (offset, value) in [
            (4, 138.0),
            (8, 32.0),
            (12, 18.0),
            (16, 4.0),
            (20, f32::from_bits(128.0f32.to_bits() + 1)),
            (24, 30.0),
            (28, f32::from_bits(146.0f32.to_bits() + 1)),
            (32, 34.0),
        ] {
            put(1, offset, value);
        }
        for (offset, value) in [
            (4, 30.0),
            (8, 30.0),
            (12, 4.0),
            (16, 4.0),
            (20, -1e30),
            (24, -1e30),
            (28, 1e30),
            (32, 1e30),
        ] {
            put(2, offset, value);
        }
        for (offset, value) in [
            (4, 30.0),
            (8, 30.0),
            (12, 4.0),
            (16, 4.0),
            (20, -2.0),
            (24, 28.0),
            (28, 2.0),
            (32, 32.0),
        ] {
            put(3, offset, value);
        }
        let mut memory = MockMemory::new();
        memory.map(
            base + crate::item_offsets::V1_WORLD,
            world.to_le_bytes().to_vec(),
        );
        let mut world_bytes = vec![0; 0x318];
        world_bytes[0x310..0x314].copy_from_slice(&begin.to_le_bytes());
        world_bytes[0x314..0x318].copy_from_slice(&(begin + raw.len() as u32).to_le_bytes());
        memory.map(world, world_bytes);
        memory.map(begin, raw);
        let rooms = Game::new(&mut memory, base).scan_rooms(230, 100).unwrap();
        assert_eq!(rooms.len(), 3);
        assert_eq!(
            (
                rooms[0].center_col,
                rooms[0].center_row,
                rooms[0].width,
                rooms[0].height
            ),
            (10, 12, 4, 6)
        );
        assert_eq!(
            (rooms[1].col, rooms[1].row, rooms[1].bounds_source),
            (129, 30, "native-room-float-bounds")
        );
        assert_eq!(
            (rooms[2].col, rooms[2].row, rooms[2].bounds_source),
            (28, 28, "native-room-centre-size")
        );
    }
}
