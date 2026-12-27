//! 局部地图读取的纯区域规划。
//!
//! 只处理用户给出的矩形范围，不连接游戏，也不读取或写入地图。
//! 真实读取层使用这里的结果，再按一次地图快照核对来源没有变化。

use serde_json::Value;

type Result<T> = std::result::Result<T, String>;
pub(crate) const MAX_REGION_CELLS: usize = 150_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Region {
    pub r0: i32,
    pub c0: i32,
    pub r1: i32,
    pub c1: i32,
}

impl Region {
    pub(crate) fn rows(self) -> i32 {
        self.r1 - self.r0 + 1
    }

    pub(crate) fn cols(self) -> i32 {
        self.c1 - self.c0 + 1
    }

    pub(crate) fn cells(self) -> usize {
        (self.rows() as usize) * (self.cols() as usize)
    }
}

fn integer(value: Option<&Value>, default: i64) -> i64 {
    value.and_then(Value::as_i64).unwrap_or(default)
}

/// 按地图边界裁剪区域，并限制一次请求读取的总格数。
///
/// 保持现有页面约定，缺省起点为 0，缺省终点为地图末格，超出右下边界
/// 会裁剪到地图内，反向或完全在地图外的区域会被跳过。
pub(crate) fn normalize(
    input: &[Value],
    width: i32,
    height: i32,
    max_cells: usize,
) -> Result<Vec<Region>> {
    if width <= 0 || height <= 0 {
        return Err("地图尺寸无效".into());
    }
    if input.is_empty() {
        return Err("没有请求任何区域".into());
    }
    let mut total = 0usize;
    let mut output = Vec::with_capacity(input.len());
    for row in input {
        let r0 = integer(row.get("r0"), 0).max(0) as i32;
        let c0 = integer(row.get("c0"), 0).max(0) as i32;
        let r1 = integer(row.get("r1"), i64::from(height) - 1).min(i64::from(height) - 1) as i32;
        let c1 = integer(row.get("c1"), i64::from(width) - 1).min(i64::from(width) - 1) as i32;
        if r0 > r1 || c0 > c1 {
            continue;
        }
        let region = Region { r0, c0, r1, c1 };
        total = total
            .checked_add(region.cells())
            .ok_or("地图区域数量溢出")?;
        if total > max_cells {
            return Err(format!("本次地图区域过大（上限 {max_cells} 格）"));
        }
        output.push(region);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn clips_only_the_right_and_bottom_edges() {
        let rows = vec![json!({"r0": 2, "c0": 3, "r1": 99, "c1": 99})];
        assert_eq!(
            normalize(&rows, 5, 4, MAX_REGION_CELLS).unwrap(),
            [Region {
                r0: 2,
                c0: 3,
                r1: 3,
                c1: 4
            }]
        );
    }

    #[test]
    fn skips_reverse_and_outside_regions_without_affecting_valid_ones() {
        let rows = vec![
            json!({"r0": 3, "c0": 2, "r1": 1, "c1": 2}),
            json!({"r0": 40, "c0": 0, "r1": 50, "c1": 2}),
            json!({"r0": -2, "c0": -4, "r1": 0, "c1": 1}),
        ];
        assert_eq!(
            normalize(&rows, 5, 4, MAX_REGION_CELLS).unwrap(),
            [Region {
                r0: 0,
                c0: 0,
                r1: 0,
                c1: 1
            }]
        );
    }

    #[test]
    fn enforces_the_total_cell_limit_across_regions() {
        let rows = vec![
            json!({"r0": 0, "c0": 0, "r1": 99, "c1": 99}),
            json!({"r0": 100, "c0": 0, "r1": 199, "c1": 99}),
        ];
        let error = normalize(&rows, 100, 200, 15_000).unwrap_err();
        assert!(error.contains("15000"));
    }

    #[test]
    fn missing_values_use_the_whole_map() {
        let rows = vec![json!({})];
        assert_eq!(
            normalize(&rows, 2, 3, MAX_REGION_CELLS).unwrap(),
            [Region {
                r0: 0,
                c0: 0,
                r1: 2,
                c1: 1
            }]
        );
    }

    #[test]
    fn rejects_empty_input_and_invalid_dimensions() {
        assert!(normalize(&[], 2, 2, MAX_REGION_CELLS).is_err());
        assert!(normalize(&[json!({})], 0, 2, MAX_REGION_CELLS).is_err());
    }
}
