//! The object table follows the grid and a quarter-resolution auxiliary grid.
//! Record links are absolute end positions, not persistent IDs of live objects.
use crate::template::Template;
use serde::Serialize;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Marker {
    pub id: String,
    pub col: usize,
    pub row: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ObjectTable {
    pub markers: Vec<Marker>,
    pub skipped: usize,
    /// Positions in the original object table, before invalid points were
    /// excluded. Never clamp a rejected coordinate to a valid template cell.
    pub rejected: Vec<Rejected>,
    pub segment_count: usize,
    pub segment_start: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Rejected {
    pub record: usize,
    pub id: String,
    pub pixel_bits: [u32; 2],
}

type Result<T> = std::result::Result<T, &'static str>;
fn word(b: &[u8], i: usize) -> Result<u32> {
    let bytes = b.get(i..i + 4).ok_or("结构对象记录截断")?;
    Ok(u32::from_le_bytes(bytes.try_into().unwrap()))
}

fn coordinate(bits: u32, size: u32) -> Option<usize> {
    let pixels = f32::from_bits(bits);
    if !pixels.is_finite() || pixels < 30.0 || pixels >= size as f32 * 60.0 || pixels % 60.0 != 30.0
    {
        return None;
    }
    Some((pixels / 60.0) as usize)
}

impl Template {
    pub fn objects(&self, bytes: &[u8]) -> Result<ObjectTable> {
        let grid = &self.grid;
        let cells = (grid.width as usize)
            .checked_mul(grid.height as usize)
            .ok_or("对象表尺寸异常")?;
        let start = self
            .tail_start
            .checked_add((cells / 4).checked_mul(7).ok_or("对象表长度异常")?)
            .ok_or("对象表位置异常")?;
        if start > bytes.len()
            || word(bytes, start)? != 0
            || word(bytes, start + 4)? != 0
            || !matches!(word(bytes,start+8)?, y if y==0 || y==grid.height/2)
        {
            return Err("无法识别结构对象表");
        }
        let count = word(bytes, start + 12)? as usize;
        if count > 4096 || count > bytes.len() / 52 {
            return Err("模板对象数异常");
        }
        let mut cursor = start + 16;
        let mut markers = Vec::with_capacity(count);
        let mut rejected = Vec::new();
        for record in 1..=count {
            let len = word(bytes, cursor)? as usize;
            if !(2..=65).contains(&len) {
                return Err("对象名称长度异常");
            }
            let key = cursor + 4 + len;
            let raw = bytes.get(cursor + 4..key).ok_or("对象名称截断")?;
            if raw[len - 1] != 0
                || !raw[0].is_ascii_alphabetic()
                || !raw[..len - 1]
                    .iter()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
            {
                return Err("模板对象标识无效");
            }
            let id = std::str::from_utf8(&raw[..len - 1])
                .unwrap()
                .to_ascii_lowercase();
            let next = word(bytes, key)? as usize;
            if next > bytes.len() || next < key + 44 {
                return Err("结构对象边界异常");
            }
            // Some records have a typed suffix after the common transform.
            let end = if word(bytes, next - 4)? as usize == next {
                next
            } else if id == "chest_lev1_coop" && bytes[next - 5..next] == [1, 0, 0, 0, 0] {
                next - 5
            } else if id == "greate_portal"
                && grid.version == 629
                && bytes[next - 2..next] == [0, 0]
            {
                next - 2
            } else {
                return Err("不支持的结构对象尾部");
            };
            if end < key + 44
                || word(bytes, end - 4)? as usize != end
                || word(bytes, end - 8)? != 2
                || bytes[end - 16..end - 8] != [0, 0, 0, 0, 0, 1, 1, 0]
                || word(bytes, end - 40)? != u32::MAX
            {
                return Err("结构对象坐标记录不完整");
            }
            let pixel_bits = [word(bytes, end - 36)?, word(bytes, end - 32)?];
            let x = coordinate(pixel_bits[0], grid.width);
            let y = coordinate(pixel_bits[1], grid.height);
            if let (Some(col), Some(row)) = (x, y) {
                markers.push(Marker { id, col, row });
            } else {
                rejected.push(Rejected {
                    record,
                    id,
                    pixel_bits,
                });
            }
            cursor = next;
        }
        let segment_count = word(bytes, cursor)? as usize;
        let padding = if grid.version < 623 { 4 } else { 5 };
        if segment_count > 4096
            || cursor + 4 + segment_count * 32 + padding != bytes.len()
            || bytes[bytes.len() - padding..].iter().any(|&c| c != 0)
        {
            return Err("对象表和分段边界不一致");
        }
        Ok(ObjectTable {
            markers,
            skipped: rejected.len(),
            rejected,
            segment_count,
            segment_start: cursor,
        })
    }
}

impl ObjectTable {
    /// Coordinates in the registered bounding box, excluding file padding.
    /// Unresolved, duplicate, out-of-bounds and segmented anchors are preview-only.
    pub fn fixed_markers(&self, tpl: &Template) -> Option<Vec<Marker>> {
        if self.skipped != 0 {
            return None;
        }
        self.aligned_markers(tpl)
    }

    /// Valid positions only, for diagnostics with an explicit skipped count.
    /// Never substitute this list for fixed_markers in an exact match.
    pub fn aligned_markers(&self, tpl: &Template) -> Option<Vec<Marker>> {
        if self.segment_count != 0 || self.markers.is_empty() {
            return None;
        }
        let [x, y, r, b] = tpl.grid.bounds.map(|v| v as usize);
        let mut seen = BTreeSet::new();
        for m in &self.markers {
            if !(x..=r).contains(&m.col) || !(y..=b).contains(&m.row) || !seen.insert(m) {
                return None;
            }
        }
        Some(
            self.markers
                .iter()
                .map(|m| Marker {
                    id: m.id.clone(),
                    col: m.col - x,
                    row: m.row - y,
                })
                .collect(),
        )
    }
}

impl Template {
    pub fn fixed_layers(
        &self,
        map: &[(u16, u16)],
        width: usize,
        bounds: [usize; 4],
        ids: &std::collections::BTreeMap<u16, u16>,
    ) -> Option<serde_json::Value> {
        let [left, top, right, bottom] = self.grid.bounds;
        if bounds[2..] != [(right - left + 1) as usize, (bottom - top + 1) as usize] {
            return None;
        }
        let cells: Vec<_> = self
            .cells
            .iter()
            .map(|&(i, a, b)| {
                (
                    (i % self.grid.width - left) as usize,
                    (i / self.grid.width - top) as usize,
                    (a.unwrap_or(u16::MAX), b.unwrap_or(u16::MAX)),
                )
            })
            .collect();
        crate::portal_room::check_layers(map, width, bounds, &cells, ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::decode;
    use std::{fs, path::Path};

    fn capture() -> Vec<u8> {
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/research/portal-clean-room-20261026/reentry-20261026/portal.map.source.bin")).unwrap()
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn sample_has_two_anchors_and_a_segment_directory() {
        let bytes = capture();
        let tpl = decode(&bytes).unwrap();
        let table = tpl.objects(&bytes).unwrap();
        assert_eq!((table.segment_count, table.skipped), (9, 0));
        assert_eq!(
            table.markers,
            vec![
                Marker {
                    id: "portal".into(),
                    col: 13,
                    row: 12
                },
                Marker {
                    id: "prison_door".into(),
                    col: 51,
                    row: 12
                }
            ]
        );
        assert!(table.fixed_markers(&tpl).is_none());
        let mut fixed = ObjectTable {
            segment_count: 0,
            ..table
        };
        assert_eq!(fixed.fixed_markers(&tpl).unwrap()[0].col, 10);
        fixed.skipped = 1;
        assert!(fixed.fixed_markers(&tpl).is_none());
        assert_eq!(fixed.aligned_markers(&tpl).unwrap()[0].col, 10);
        fixed.skipped = 0;
        fixed.markers.push(fixed.markers[0].clone());
        assert!(fixed.fixed_markers(&tpl).is_none());
        assert!(fixed.aligned_markers(&tpl).is_none());
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn reject_invalid_record_boundaries_and_never_clamp_bad_positions() {
        let bytes = capture();
        let tpl = decode(&bytes).unwrap();
        let table = tpl.objects(&bytes).unwrap();
        let start = tpl.tail_start + 56 * 21 / 4 * 7;
        let pos = start + 16;
        let link = pos + 4 + word(&bytes, pos).unwrap() as usize;
        let next = word(&bytes, link).unwrap() as usize;
        for len in [0, start, start + 12, link, next, bytes.len() - 1] {
            assert!(tpl.objects(&bytes[..len]).is_err());
        }
        for at in [
            start,
            start + 12,
            pos,
            link,
            next - 40,
            next - 8,
            next - 4,
            table.segment_start,
        ] {
            let mut bad = bytes.clone();
            bad[at..at + 4].fill(0x77);
            assert!(tpl.objects(&bad).is_err(), "{at}");
        }
        for x in [f32::NAN, 0.0, -30.0, 50000.0, 32.0] {
            let mut bad = bytes.clone();
            bad[next - 36..next - 32].copy_from_slice(&x.to_le_bytes());
            let table = tpl.objects(&bad).unwrap();
            assert_eq!((table.markers.len(), table.skipped), (1, 1));
            assert_eq!(table.markers[0].id, "prison_door");
            assert_eq!(table.rejected.len(), 1);
            assert_eq!(table.rejected[0].id, "portal");
            assert_eq!(table.rejected[0].record, 1);
            assert_eq!(table.rejected[0].pixel_bits[0], x.to_bits());
        }
    }

    #[test]
    fn installed_template_object_directory_when_configured() {
        let Some(root) = std::env::var_os("CTW_RECIPE_TEST_DATA") else {
            return;
        };
        let root = Path::new(&root).parent().unwrap().join("Levels");
        let rows: Vec<serde_json::Value> = serde_json::from_str(include_str!(
            "../../../../app/src-tauri/src/data/structure_templates.json"
        ))
        .unwrap();
        let mut totals = [0usize; 6];
        for entry in rows {
            let name = entry[0].as_str().unwrap();
            let bytes = fs::read(root.join(name)).unwrap();
            let tpl = decode(&bytes).unwrap();
            let table = tpl
                .objects(&bytes)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            totals[0] += 1;
            totals[1] += usize::from(!table.markers.is_empty());
            totals[2] += table.markers.len();
            totals[3] += table.skipped;
            totals[4] += usize::from(table.segment_count != 0);
            totals[5] += usize::from(table.fixed_markers(&tpl).is_some());
            for m in table.markers {
                assert!(m.col < tpl.grid.width as usize && m.row < tpl.grid.height as usize);
            }
        }
        eprintln!("object tables: {totals:?}");
        assert_eq!(totals, [1367, 583, 2949, 8, 5, 564]);
    }
}
