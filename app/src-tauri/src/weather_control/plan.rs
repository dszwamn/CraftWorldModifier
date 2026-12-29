//! User-facing weather operations. Coordinates are zero-based map cells.
use serde::{Deserialize, Serialize};
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Plan {
    Clear {},
    Natural {},
    Sunny {
        seconds: u32,
    },
    Rain {
        level: i32,
        seconds: Option<u32>,
    },
    Snow {
        level: i32,
        seconds: Option<u32>,
    },
    Climate {
        climate: i32,
        /// None only changes the climate. 1..=3 selects matching rain or snow,
        /// 0 means clear and sunny in the hot climate.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        weather: Option<i32>,
        seconds: u32,
    },
    Band {
        snow: bool,
        level: i32,
        col: i32,
        width: i32,
        speed: f32,
        end_col: Option<i32>,
        seconds: u32,
    },
    Lightning {
        count: u32,
        interval_ms: u64,
        seconds: u32,
    },
    Tornado {
        col: i32,
        row: i32,
        count: u32,
        seconds: u32,
    },
    FireRain {
        col: i32,
        row: i32,
        width: i32,
        count: u32,
        interval_ms: u64,
    },
}
use Plan::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct Map {
    pub w: i32,
    pub h: i32,
}
impl Plan {
    pub(super) fn validate(self, map: Map) -> Result<()> {
        let Map { w, h } = map;
        if !(1..=1000).contains(&w) || !(1..=1000).contains(&h) {
            return Err("请重新读取地图。".into());
        }
        let check = |x, y| {
            if (0..w).contains(&x) && (0..h).contains(&y) {
                Ok(())
            } else {
                Err("所选位置不在当前地图内。".to_owned())
            }
        };
        if self.seconds().is_some_and(|v| v > 86400) {
            return Err("持续时间最长 24 小时。".into());
        }
        match self {
            Rain { level, .. } | Snow { level, .. } | Band { level, .. }
                if !(1..=3).contains(&level) =>
            {
                return Err("请选择小、中或强三档降水。".into())
            }
            Climate { climate, .. } if !(0..=2).contains(&climate) => {
                return Err("请选择寒冷、温带或炎热气候。".into())
            }
            Climate {
                climate,
                weather: Some(level),
                ..
            } if (climate == 2 && level != 0) || (climate != 2 && !(1..=3).contains(&level)) => {
                return Err("联动天气必须与气候相符。寒冷降雪、温带降雨、炎热放晴。".into())
            }
            Lightning { interval_ms, .. } | FireRain { interval_ms, .. }
                if !(150..=10000).contains(&interval_ms) =>
            {
                return Err("间隔应在 150 到 10000 毫秒之间。".into())
            }
            _ => {}
        }
        match self {
            Band {
                col,
                width,
                speed,
                end_col,
                ..
            } => {
                check(col, 0)?;
                if !(4..=w).contains(&width) {
                    return Err(format!("降水范围应为 4 到 {w} 格。"));
                }
                if !speed.is_finite() || speed.abs() > 30. {
                    return Err("雨雪带速度须在每秒 −30 至 30 格之间。".into());
                }
                if let Some(end) = end_col {
                    check(end, 0)?;
                    if (col - width / 2).clamp(0, w - width)
                        == (end - width / 2).clamp(0, w - width)
                    {
                        return Err("起点与终点覆盖相同范围，请减小宽度或移动终点。".into());
                    }
                    if (end - col) as f32 * speed <= 0. {
                        return Err("终点必须位于移动方向上。".into());
                    }
                }
            }
            Lightning { count, seconds, .. } => {
                if !(1..=30).contains(&count) || seconds > 600 {
                    return Err("闪电可选 1 至 30 道，雷暴最长 600 秒。".into());
                }
            }
            Tornado {
                col,
                row,
                count,
                seconds,
            } => {
                check(col, row)?;
                if count == 0 || count > 5 || count > w as u32 || seconds > 600 {
                    return Err("龙卷风可选 1 至 5 股，维持时间最长 600 秒。".into());
                }
            }
            FireRain {
                col,
                row,
                width,
                count,
                ..
            } => {
                check(col, row)?;
                if row < 1 {
                    return Err("火雨落点上方至少要留一格。".into());
                }
                if !(1..=w).contains(&width) || !(1..=30).contains(&count) {
                    return Err(format!("火雨可选 1 至 30 枚，宽度应为 1 到 {w} 格。"));
                }
            }
            _ => {}
        }
        Ok(())
    }
    pub(super) fn name(self) -> &'static str {
        match self {
            Clear {} => "立即放晴",
            Natural {} => "恢复自然天气",
            Sunny { .. } => "锁定晴天",
            Rain { .. } => "降雨",
            Snow { .. } => "降雪",
            Climate {
                climate: 0,
                weather: Some(_),
                ..
            } => "寒冷 · 降雪",
            Climate {
                climate: 1,
                weather: Some(_),
                ..
            } => "温带 · 降雨",
            Climate {
                climate: 2,
                weather: Some(_),
                ..
            } => "炎热 · 晴天",
            Climate { climate: 0, .. } => "寒冷气候",
            Climate { climate: 1, .. } => "温带气候",
            Climate { .. } => "炎热气候",
            Band { snow: true, .. } => "局部降雪",
            Band { .. } => "局部降雨",
            Lightning { seconds: 0, .. } => "闪电",
            Lightning { .. } => "雷暴",
            Tornado { .. } => "龙卷风",
            FireRain { .. } => "火雨",
        }
    }
    pub(super) fn hazard(self) -> bool {
        matches!(self, Tornado { .. } | Lightning { .. } | FireRain { .. })
    }
    pub(super) fn seconds(self) -> Option<u32> {
        match self {
            Rain { seconds, .. } | Snow { seconds, .. } => seconds,
            Sunny { seconds } | Climate { seconds, .. } | Band { seconds, .. } => Some(seconds),
            Tornado { seconds, .. } | Lightning { seconds, .. } if seconds > 0 => Some(seconds),
            _ => None,
        }
    }
    pub(super) fn band(self, map: Map, elapsed: f32) -> Option<(f32, f32)> {
        let Band {
            col,
            width,
            speed,
            end_col,
            ..
        } = self
        else {
            return None;
        };
        let last = map.w - width;
        let edge = |x: i32| (x - width / 2).clamp(0, last) as f32;
        let x = (edge(col) + speed * elapsed.max(0.)).clamp(0., last as f32);
        let left = match end_col {
            Some(e) if speed > 0. => x.min(edge(e)),
            Some(e) => x.max(edge(e)),
            _ => x,
        };
        Some((left, left + width as f32))
    }
    pub(super) fn point(self, map: Map, index: u32) -> (i32, i32) {
        let (col, row, width, count) = match self {
            FireRain {
                col,
                row,
                width,
                count,
                ..
            } => (col, row, width, count),
            Tornado {
                col, row, count, ..
            } => (
                col,
                row,
                ((count - 1) * 4 + 1).min(map.w as u32) as i32,
                count,
            ),
            _ => return (0, 0),
        };
        if count == 1 {
            return (col, row);
        }
        let start = (col - width / 2).clamp(0, map.w - width);
        let offset =
            (((index % count) as f64) * f64::from(width - 1) / f64::from(count - 1)).round() as i32;
        (start + offset, row)
    }
    pub(super) fn holds_sun(self) -> bool {
        matches!(
            self,
            Sunny { .. }
                | Climate {
                    climate: 2,
                    weather: Some(0),
                    ..
                }
        )
    }
    pub(super) fn rain(self) -> Option<(bool, i32)> {
        match self {
            Climate {
                climate: 0,
                weather: Some(level),
                ..
            } => Some((true, level)),
            Climate {
                climate: 1,
                weather: Some(level),
                ..
            } => Some((false, level)),
            Rain { level, .. } => Some((false, level)),
            Snow { level, .. } => Some((true, level)),
            Band { snow, level, .. } => Some((snow, level)),
            Lightning { seconds, .. } if seconds > 0 => Some((false, 3)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MAP: Map = Map { w: 230, h: 100 };
    #[test]
    fn strict_request_format() {
        for bad in [
            r#"{"kind":"clear","count":2}"#,
            r#"{"kind":"band"}"#,
            r#"{"kind":"rain","level":4}"#,
            r#"{"kind":"fire_rain","col":230,"row":20,"width":30,"count":1,"interval_ms":400}"#,
            r#"{"kind":"lightning","seconds":700,"count":1,"interval_ms":150}"#,
        ] {
            assert!(
                serde_json::from_str::<Plan>(bad).map_or(true, |x| x.validate(MAP).is_err()),
                "{bad}"
            );
        }
    }
    fn band(speed: f32, end_col: Option<i32>) -> Plan {
        Band {
            snow: false,
            level: 2,
            col: 90,
            width: 31,
            speed,
            end_col,
            seconds: 30,
        }
    }
    #[test]
    fn movement_keeps_width_and_honors_end() {
        for (s, e, expected) in [
            (3., Some(110), (95., 126.)),
            (-3., Some(60), (45., 76.)),
            (1., None, (199., 230.)),
            (-1., None, (0., 31.)),
            (0., None, (75., 106.)),
        ] {
            let b = band(s, e);
            b.validate(MAP).unwrap();
            assert_eq!(b.band(MAP, 1000.), Some(expected));
        }
        assert_eq!(band(4., None).band(MAP, 0.75), Some((78., 109.)));
        for b in [
            band(f32::NAN, None),
            band(-1., Some(110)),
            band(0., Some(85)),
            band(1., Some(230)),
        ] {
            assert!(b.validate(MAP).is_err());
        }
    }
    #[test]
    fn all_hazard_points_in_map() {
        for col in [0, 102, 229] {
            for count in 1..=30 {
                for p in [
                    FireRain {
                        col,
                        row: 1,
                        width: 20,
                        count,
                        interval_ms: 180,
                    },
                    Tornado {
                        col,
                        row: 99,
                        count: count.min(5),
                        seconds: 0,
                    },
                ] {
                    p.validate(MAP).unwrap();
                    for i in 0..count {
                        let (x, y) = p.point(MAP, i);
                        assert!((0..230).contains(&x) && (0..100).contains(&y));
                        if count == 1 {
                            assert_eq!(col, x)
                        }
                    }
                }
            }
        }
    }
}
