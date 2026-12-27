//! The preview and the final live check use the same three map cells.
//! Coordinates are map indices; no pixel conversion or changes to the world gate.
use crate::{runtime_checks::Layers, MapDimensions};
use ctw_memory::MemorySource;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct PetCell {
    pub col: i32,
    pub row: i32,
}

#[derive(Clone, Copy)]
struct Tile {
    front: u16,
    back: u16,
    explored: bool,
    water: u8,
}

impl Tile {
    fn empty(self) -> bool {
        self.front == u16::MAX
    }

    fn dry(self) -> bool {
        self.water & 31 == 0
    }

    fn layer(layers: &Layers, index: usize) -> Self {
        Self {
            front: layers.front[index] as u16,
            back: layers.w2[index] as u16,
            explored: layers.explored[index] == 1,
            water: layers.water[index] as u8,
        }
    }

    fn live(memory: &impl MemorySource, data: u32, index: u32) -> Result<Self, String> {
        let address = index
            .checked_mul(32)
            .and_then(|offset| data.checked_add(offset))
            .ok_or("出生点越界")?;
        let raw = memory
            .read(address, 13)
            .map_err(|_| "出生点地形读取失败，请重新选点")?;
        if raw.len() != 13 {
            return Err("出生点地形数据不完整".into());
        }
        Ok(Self {
            front: u16::from_le_bytes([raw[0], raw[1]]),
            back: u16::from_le_bytes([raw[2], raw[3]]),
            explored: raw[8] & 2 == 0,
            water: raw[12],
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Spot {
    Fog,
    Blocked,
    Water,
    Air,
    Low,
    Edge,
    Ground,
}

impl Spot {
    fn code(self) -> char {
        match self {
            Self::Fog => '?',
            Self::Blocked => '#',
            Self::Water => '~',
            Self::Air => '.',
            Self::Low => '^',
            Self::Edge => '!',
            Self::Ground => '+',
        }
    }

    fn require_ground(self) -> Result<(), String> {
        match self {
            Self::Ground => Ok(()),
            Self::Fog => Err("出生点尚未探索，请重新选点".into()),
            Self::Blocked => Err("出生点被占用，请选择地面上方的空格".into()),
            Self::Water => Err("出生点有积水，请选择干燥的地面".into()),
            Self::Air => Err("出生点下方没有确认可站立的地面".into()),
            Self::Low => Err("出生点上方空间不足，请重新选点".into()),
            Self::Edge => Err("出生点过于靠近地图边界，请重新选点".into()),
        }
    }
}

// A tree, decoration or object with an empty rear layer is not proof of a floor.
// For custom points require dry, explored space for the pet and its head.
fn classify(head: Tile, feet: Tile, floor: Tile) -> Spot {
    if !feet.explored {
        return Spot::Fog;
    }
    if !feet.empty() {
        return Spot::Blocked;
    }
    if !feet.dry() {
        return Spot::Water;
    }
    if !floor.explored || floor.empty() || floor.back == u16::MAX {
        return Spot::Air;
    }
    if !head.explored || !head.empty() || !head.dry() {
        return Spot::Low;
    }
    Spot::Ground
}

impl PetCell {
    fn interior(self, w: i32, h: i32) -> bool {
        (1..w - 1).contains(&self.col) && (1..h - 1).contains(&self.row)
    }

    /// A water animal needs an explored pool, not a solid ocean border or one puddle.
    pub(super) fn validate_pool(
        self,
        memory: &impl MemorySource,
        dims: MapDimensions,
    ) -> Result<(), String> {
        let (data, _, width, height, _, _) = dims;
        if !self.interior(width, height) {
            return Err("水域落点超出可操作范围".into());
        }
        let stride = width as u32;
        let i = (self.row * width + self.col) as u32;
        let deep = |index| -> Result<bool, String> {
            let t = Tile::live(memory, data, index)?;
            Ok(t.explored && t.empty() && matches!(t.water, 143 | 159))
        };
        if deep(i)? && (deep(i - 1)? || deep(i + 1)? || deep(i - stride)? || deep(i + stride)?) {
            Ok(())
        } else {
            Err("落点需要连续且有足够水深的水域".into())
        }
    }

    pub(crate) fn validate(
        self,
        memory: &impl MemorySource,
        dims: MapDimensions,
    ) -> Result<(), String> {
        let (data, _, width, height, _, _) = dims;
        if !self.interior(width, height) {
            return Spot::Edge.require_ground();
        }
        let i = (self.row * width + self.col) as u32;
        let stride = width as u32;
        classify(
            Tile::live(memory, data, i - stride)?,
            Tile::live(memory, data, i)?,
            Tile::live(memory, data, i + stride)?,
        )
        .require_ground()
    }
}

pub(super) fn preview(layers: &Layers, width: i32, height: i32) -> (String, usize) {
    let mut terrain = String::with_capacity(layers.front.len());
    let mut available = 0;
    let stride = width as usize;
    for row in 0..height {
        for col in 0..width {
            let cell = PetCell { col, row };
            let i = row as usize * stride + col as usize;
            let spot = if cell.interior(width, height) {
                classify(
                    Tile::layer(layers, i - stride),
                    Tile::layer(layers, i),
                    Tile::layer(layers, i + stride),
                )
            } else {
                Spot::Edge
            };
            terrain.push(spot.code());
            if spot == Spot::Ground {
                available += 1;
            }
        }
    }
    (terrain, available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;

    fn test_column(
        head: (u16, u16, u8, u8),
        feet: (u16, u16, u8, u8),
        floor: (u16, u16, u8, u8),
    ) -> (MockMemory, Layers) {
        let mut bytes = vec![0u8; 9 * 32];
        let mut layers = Layers {
            front: vec![65535; 9],
            w2: vec![65535; 9],
            bg: vec![0; 9],
            water: vec![0; 9],
            explored: vec![1; 9],
        };
        for (i, (a, b, flags, water)) in [(1, head), (4, feet), (7, floor)] {
            let pos = i * 32;
            bytes[pos..pos + 2].copy_from_slice(&a.to_le_bytes());
            bytes[pos + 2..pos + 4].copy_from_slice(&b.to_le_bytes());
            bytes[pos + 8] = flags;
            bytes[pos + 12] = water;
            layers.front[i] = a as i64;
            layers.w2[i] = b as i64;
            layers.water[i] = water as i64;
            layers.explored[i] = i64::from(flags & 2 == 0);
        }
        let mut memory = MockMemory::new();
        memory.map(0x10000, bytes);
        (memory, layers)
    }

    const EMPTY: (u16, u16, u8, u8) = (65535, 65535, 0, 128);
    const FLOOR: (u16, u16, u8, u8) = (3, 3, 16, 0);
    const DIMS: MapDimensions = (0x10000, 0x20000, 3, 3, 180., 180.);
    const CENTER: PetCell = PetCell { col: 1, row: 1 };

    #[test]
    fn preview_and_final_read_use_identical_terrain_rules() {
        let wet = (65535, 65535, 0, 129);
        let fog = (65535, 65535, 2, 0);
        for (head, feet, floor, expected) in [
            (EMPTY, EMPTY, FLOOR, '+'),
            (EMPTY, (65535, 4, 0, 0), FLOOR, '+'),
            (EMPTY, EMPTY, EMPTY, '.'),
            (EMPTY, EMPTY, (4, 65535, 0, 0), '.'),
            (EMPTY, EMPTY, (4, 4, 2, 0), '.'),
            (EMPTY, wet, FLOOR, '~'),
            (EMPTY, fog, FLOOR, '?'),
            (EMPTY, FLOOR, FLOOR, '#'),
            (wet, EMPTY, FLOOR, '^'),
            (fog, EMPTY, FLOOR, '^'),
            (FLOOR, EMPTY, FLOOR, '^'),
        ] {
            let (mem, layers) = test_column(head, feet, floor);
            let (terrain, count) = preview(&layers, 3, 3);
            assert_eq!(terrain, format!("!!!!{expected}!!!!"));
            assert_eq!(count, usize::from(expected == '+'));
            let before = mem.snapshot();
            assert_eq!(CENTER.validate(&mem, DIMS).is_ok(), expected == '+');
            assert_eq!(mem.snapshot(), before);
        }
    }

    #[test]
    fn rejects_changed_terrain_edges_and_truncated_reads() {
        let (memory, previewed) = test_column(EMPTY, EMPTY, FLOOR);
        assert_eq!(preview(&previewed, 3, 3).1, 1);
        let (changed, _) = test_column(EMPTY, (65535, 65535, 0, 1), FLOOR);
        assert!(CENTER.validate(&changed, DIMS).is_err());
        for (col, row) in [
            (-1, 1),
            (1, -1),
            (0, 1),
            (1, 0),
            (1, 2),
            (2, 1),
            (i32::MAX, 1),
            (1, i32::MIN),
        ] {
            assert!(PetCell { col, row }.validate(&memory, DIMS).is_err());
        }
        assert!(CENTER.validate(&MockMemory::new(), DIMS).is_err());
    }

    #[test]
    fn only_whole_map_cells_are_accepted() {
        for invalid in [
            r#"{"col":1}"#,
            r#"{"col":1.1,"row":1}"#,
            r#"{"x":1,"y":1}"#,
            r#"{"col":1,"row":1,"extra":2}"#,
        ] {
            assert!(serde_json::from_str::<PetCell>(invalid).is_err());
        }
        assert_eq!(
            serde_json::from_str::<PetCell>(r#"{"col":1,"row":1}"#).unwrap(),
            CENTER
        );
    }
}
