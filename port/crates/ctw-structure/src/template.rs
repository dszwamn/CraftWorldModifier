//! Read the template grid after the property and resource dictionaries.
//! The four leading coordinates are inclusive bounds, not a tile ownership mask.

use std::collections::BTreeMap;

const CELL_BYTES: usize = 22;
const EMPTY: u16 = u16::MAX;

#[derive(Debug, PartialEq, Eq)]
pub struct Grid {
    pub version: u32,
    pub width: u32,
    pub height: u32,
    pub bounds: [u32; 4],
}

/// Row-major sparse tiles. A missing layer is distinct from resource 0.
#[derive(Debug, PartialEq, Eq)]
pub struct Template {
    pub(crate) tail_start: usize,
    pub grid: Grid,
    pub names: BTreeMap<u16, String>,
    pub cells: Vec<(u32, Option<u16>, Option<u16>)>,
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, size: usize) -> Result<&[u8], &'static str> {
        let (chunk, rest) = self.0.split_at_checked(size).ok_or("结构文件截断")?;
        self.0 = rest;
        Ok(chunk)
    }

    fn word(&mut self) -> Result<u32, &'static str> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn name(&mut self) -> Result<&str, &'static str> {
        let len = self.word()? as usize;
        if !(2..=4096).contains(&len) {
            return Err("结构字典名称长度无效");
        }
        let raw = self.take(len)?;
        if raw[len - 1] != 0 || raw[..len - 1].contains(&0) {
            return Err("结构字典名称无效");
        }
        std::str::from_utf8(&raw[..len - 1]).map_err(|_| "结构字典名称编码无效")
    }
}

pub fn parse(bytes: &[u8]) -> Result<Grid, &'static str> {
    decode(bytes).map(|template| template.grid)
}

pub fn decode(bytes: &[u8]) -> Result<Template, &'static str> {
    let mut r = Reader(bytes);
    let version = r.word()?;
    if !matches!(version, 616 | 617 | 623 | 624 | 626..=629) {
        return Err("未核验的结构文件版本");
    }
    let bounds = [r.word()?, r.word()?, r.word()?, r.word()?];
    r.take(8)?;
    let properties = r.word()?;
    if properties > 4096 {
        return Err("结构属性数异常");
    }
    for _ in 0..properties {
        r.name()?;
        let size = match r.word()? {
            1 => 1,
            2 => 4,
            5 => 8,
            _ => return Err("未知结构属性类型"),
        };
        r.take(size)?;
    }
    let resources = r.word()?;
    if resources > 65536 {
        return Err("结构资源数异常");
    }
    let mut names = BTreeMap::new();
    for _ in 0..resources {
        let id = u16::try_from(r.word()?).map_err(|_| "模板资源编号越界")?;
        if id == EMPTY || names.insert(id, r.name()?.to_owned()).is_some() {
            return Err("模板资源编号重复或无效");
        }
        r.word()?;
    }
    let width = r.word()?;
    let height = r.word()?;
    let [left, top, right, bottom] = bounds;
    if !(1..=400).contains(&width)
        || !(1..=400).contains(&height)
        || left > right
        || top > bottom
        || right >= width
        || bottom >= height
        || r.0.len() < (width * height) as usize * CELL_BYTES
    {
        return Err("模板网格尺寸、边界或格子数据无效");
    }
    let layer = |id: u16| {
        if id == EMPTY {
            Ok(None)
        } else if names.contains_key(&id) {
            Ok(Some(id))
        } else {
            Err("格子引用了模板字典中不存在的资源")
        }
    };
    let mut actual = [width, height, 0, 0];
    let mut cells = Vec::new();
    for index in 0..width * height {
        let cell = r.take(CELL_BYTES)?;
        let front = layer(u16::from_le_bytes([cell[0], cell[1]]))?;
        let inner = layer(u16::from_le_bytes([cell[2], cell[3]]))?;
        if cell[4..6] != [255, 255] {
            return Err("模板含未识别图层");
        }
        if front.is_none() && inner.is_none() {
            continue;
        }
        let (x, y) = (index % width, index / width);
        actual[0] = actual[0].min(x);
        actual[1] = actual[1].min(y);
        actual[2] = actual[2].max(x);
        actual[3] = actual[3].max(y);
        cells.push((index, front, inner));
    }
    if actual != bounds {
        return Err("模板逐格内容与文件边界不一致");
    }
    Ok(Template {
        tail_start: bytes.len() - r.0.len(),
        grid: Grid {
            version,
            width,
            height,
            bounds,
        },
        names,
        cells,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<u8> {
        let mut b: Vec<u8> = [629u32, 0, 0, 0, 5, 0, 3, 1, 2]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        b.extend_from_slice(b"x\0");
        b.extend_from_slice(&1u32.to_le_bytes());
        b.push(1);
        b.extend([1u32, 200, 2].into_iter().flat_map(u32::to_le_bytes));
        b.extend_from_slice(b"y\0");
        b.extend([99u32, 1, 6].into_iter().flat_map(u32::to_le_bytes));
        for (front, inner) in [
            (200, EMPTY),
            (EMPTY, EMPTY),
            (EMPTY, 200),
            (200, 200),
            (EMPTY, EMPTY),
            (200, EMPTY),
        ] {
            b.extend(front.to_le_bytes());
            b.extend(inner.to_le_bytes());
            b.extend(EMPTY.to_le_bytes());
            b.extend([0; 16]);
        }
        b
    }

    #[test]
    fn one_column_has_a_real_width() {
        let grid = parse(&sample()).unwrap();
        assert_eq!((grid.width, grid.height), (1, 6));
        assert_eq!(grid.bounds, [0, 0, 0, 5]);
    }
    #[test]
    fn two_layers_keep_gaps_and_zero_resource() {
        let mut b = sample();
        let template = decode(&b).unwrap();
        assert_eq!(
            template.cells,
            vec![
                (0, Some(200), None),
                (2, None, Some(200)),
                (3, Some(200), Some(200)),
                (5, Some(200), None)
            ]
        );
        assert_eq!(template.names[&200], "y");
        let start = b.len() - 6 * CELL_BYTES;
        b[47..51].fill(0);
        for cell in b[start..].chunks_exact_mut(CELL_BYTES) {
            for offset in [0, 2] {
                if cell[offset] == 200 {
                    cell[offset] = 0;
                }
            }
        }
        assert_eq!(decode(&b).unwrap().cells[0].1, Some(0));
    }

    #[test]
    fn rejects_missing_resources_unsupported_layers_and_stale_bounds() {
        let b = sample();
        let start = b.len() - 6 * CELL_BYTES;
        for (offset, value) in [(0, 201u16), (4, 200), (0, EMPTY)] {
            let mut corrupt = b.clone();
            corrupt[start + offset..start + offset + 2].copy_from_slice(&value.to_le_bytes());
            assert!(decode(&corrupt).is_err());
        }
    }

    #[test]
    fn rejects_every_truncation_and_unknown_fields() {
        let b = sample();
        for i in 0..b.len() {
            assert!(parse(&b[..i]).is_err());
        }
        for offset in [0, 12, 28, 32, 38, 43, 51, 61, 65] {
            let mut corrupt = b.clone();
            corrupt[offset..offset + 4].fill(255);
            assert!(parse(&corrupt).is_err(), "offset {offset}");
        }
    }
}
