use crate::Game;
use ctw_memory::MemorySource;

/// 属性记录步长与值偏移。来源：Python `MAGIC_PROP_STRIDE` / `MAGIC_VALUE_OFF`。
pub mod magic_offsets {
    pub const PROP_STRIDE: u32 = 0x70;
    pub const VALUE_OFF: u32 = 0x30;
}

/// 一个已定位的法术字段。
#[derive(Debug, Clone)]
pub struct MagicField {
    pub name: &'static str,
    pub label: &'static str,
    /// "int" 或 "float"
    pub kind: &'static str,
    pub default_value: f64,
    pub address: u32,
    pub value: f64,
}

/// 一个已定位的法术。
#[derive(Debug, Clone)]
pub struct MagicItem {
    pub id: &'static str,
    pub title: &'static str,
    pub record: u32,
    /// 与默认值命中的字段数 —— 用来区分玩家法术和同名的怪物/XML 副本。
    pub score: usize,
    pub fields: Vec<MagicField>,
}

/// 单个法术的定义：(id, 中文名, [(键名, 字段名, 标签, 类型, 默认值)])。
///
/// `keys` 是属性记录里必须**按顺序**出现的名字；第一个键是法术自己的 id。
pub struct MagicDef {
    pub id: &'static str,
    pub title: &'static str,
    pub keys: &'static [&'static str],
    pub fields: &'static [(&'static str, &'static str, &'static str, f64)],
}

/// 判定标识符字节（字母/数字/下划线）。
fn is_ident(value: u8) -> bool {
    value == 95 || value.is_ascii_digit() || value.is_ascii_alphabetic()
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// 扫描私有堆，找出每个受支持法术的属性记录（只读）。
    ///
    /// 只接受「键名按顺序逐一对上」的候选，再按默认值命中数排序取最高分。
    /// 找不到就是找不到 —— 不猜地址。
    pub fn scan_magic_items(&mut self) -> Result<Vec<MagicItem>, String> {
        // 候选：法术 id → [(score, record, fields)]
        let mut best: Vec<(&'static str, usize, u32, Vec<MagicField>)> = Vec::new();
        for def in MAGIC_DEFS.iter() {
            best.push((def.id, 0, 0, Vec::new()));
        }
        let regions = self.mem.writable_private_regions();
        if regions.is_empty() {
            return Err("没有可扫描的私有堆区域".to_string());
        }
        let needle = b"magic_";
        let light_needle = b"mlight\0";
        let mut light_candidates: Vec<(u32, u32, i32)> = Vec::new();
        // 全部分术都拿到「满分」候选就不用再扫剩下的堆了。
        // Python 也是这么早停的 —— 这是 4 秒降到几百毫秒的关键。
        let strong_target = MAGIC_DEFS.len();
        for region in regions {
            if strong_count(&best) >= strong_target {
                break;
            }
            // 大块映射多为资源缓冲，跳过能显著省时间而不削弱校验。
            if region.size > 0x400000 {
                continue;
            }
            // 分块读：一次读 4MB 会让单次 ReadProcessMemory 很慢，
            // 512KB 一块、块间留 0x240 重叠避免关键字被切断。
            const CHUNK: u32 = 0x80000;
            const OVERLAP: u32 = 0x240;
            let mut offset: u32 = 0;
            while offset < region.size {
                let take = CHUNK.min(region.size - offset);
                let base = region.base.wrapping_add(offset);
                if let Ok(bytes) = self.mem.read(base, take as usize) {
                    // magic_ 关键字
                    for hit in find_all(&bytes, needle) {
                        if hit > 0 && is_ident(bytes[hit - 1]) {
                            continue;
                        }
                        let record = base.wrapping_add(hit as u32);
                        for def in MAGIC_DEFS.iter() {
                            if let Some(item) = self.try_magic_record(record, def) {
                                let slot = best.iter_mut().find(|row| row.0 == def.id);
                                if let Some(row) = slot {
                                    // 分数更高，或同分但地址更低 → 采用
                                    if item.2 > row.1 || (item.2 == row.1 && item.0 < row.2) {
                                        row.1 = item.2;
                                        row.2 = item.0;
                                        row.3 = item.1;
                                    }
                                }
                            }
                        }
                    }
                    // mlight 的可见半径在另一处记录
                    for hit in find_all(&bytes, light_needle) {
                        let record = base.wrapping_add(hit as u32);
                        let Ok(window) = self.mem.read(record, 0x38) else {
                            continue;
                        };
                        let radius = i32::from_le_bytes([
                            window[0x34],
                            window[0x35],
                            window[0x36],
                            window[0x37],
                        ]);
                        light_candidates.push((record, record.wrapping_add(0x34), radius));
                    }
                }
                if take <= OVERLAP {
                    break;
                }
                offset += take - OVERLAP;
            }
        }
        let mut items: Vec<MagicItem> = Vec::new();
        for (id, score, record, fields) in best {
            if record == 0 || fields.is_empty() {
                continue;
            }
            let title = MAGIC_DEFS
                .iter()
                .find(|def| def.id == id)
                .map(|def| def.title)
                .unwrap_or(id);
            items.push(MagicItem {
                id,
                title,
                record,
                score,
                fields,
            });
        }
        if items.is_empty() {
            return Err("没有定位到任何法术参数（可能未进入存档）".to_string());
        }
        Ok(items)
    }

    /// Re-read all property keys before reusing a record from the current
    /// world's spell catalogue. The returned addresses always come from this read.
    pub fn magic_item_at(&self, id: &str, record: u32) -> Option<MagicItem> {
        let def = MAGIC_DEFS.iter().find(|def| def.id == id)?;
        let (record, fields, score) = self.try_magic_record(record, def)?;
        Some(MagicItem { id: def.id, title: def.title, record, score, fields })
    }

    /// 校验一条候选记录，通过则返回 (record, fields, score)。
    fn try_magic_record(
        &self,
        record: u32,
        def: &MagicDef,
    ) -> Option<(u32, Vec<MagicField>, usize)> {
        let keys = def.keys;
        // 窗口要覆盖最后一个键 + 一个值 + 尾部余量
        let window = ((keys.len() as u32 - 1) * magic_offsets::PROP_STRIDE)
            + magic_offsets::PROP_STRIDE
            + 0x40;
        let block = self.mem.read(record, window as usize).ok()?;
        // 键名必须按顺序逐一出现
        for (index, name) in keys.iter().enumerate() {
            let start = (index as u32 * magic_offsets::PROP_STRIDE) as usize;
            if start >= block.len() {
                return None;
            }
            let end = block[start..]
                .iter()
                .position(|byte| *byte == 0)
                .map(|offset| start + offset)?;
            if end > start + 40 || &block[start..end] != name.as_bytes() {
                return None;
            }
        }
        // 逐字段取值并与默认值比对打分
        let mut fields: Vec<MagicField> = Vec::new();
        let mut score = 0usize;
        for (name, title, kind, default_value) in def.fields.iter() {
            let Some(key_index) = keys.iter().position(|key| key == name) else {
                continue;
            };
            if key_index == 0 {
                continue;
            }
            let offset =
                ((key_index as u32 - 1) * magic_offsets::PROP_STRIDE) + magic_offsets::VALUE_OFF;
            if offset as usize + 4 > block.len() {
                continue;
            }
            let value = if *kind == "float" {
                f32::from_le_bytes([
                    block[offset as usize],
                    block[offset as usize + 1],
                    block[offset as usize + 2],
                    block[offset as usize + 3],
                ]) as f64
            } else {
                i32::from_le_bytes([
                    block[offset as usize],
                    block[offset as usize + 1],
                    block[offset as usize + 2],
                    block[offset as usize + 3],
                ]) as f64
            };
            if !value.is_finite() {
                continue;
            }
            let matched = if *kind == "float" {
                (value - *default_value).abs() <= 0.0001
            } else {
                value == *default_value
            };
            if matched {
                score += 1;
            }
            fields.push(MagicField {
                name,
                label: title,
                kind,
                default_value: *default_value,
                address: record.wrapping_add(offset),
                value,
            });
        }
        if fields.is_empty() {
            return None;
        }
        Some((record, fields, score))
    }
}

/// 已有多少个法术拿到了「接近满分」的候选。
///
/// 满分 = 所有字段都与默认值一致；用户改过一两个字段也算（少一）。
fn strong_count(best: &[(&'static str, usize, u32, Vec<MagicField>)]) -> usize {
    best.iter()
        .filter(|(id, score, record, _)| {
            if *record == 0 {
                return false;
            }
            let total = MAGIC_DEFS
                .iter()
                .find(|def| def.id == *id)
                .map(|def| def.fields.len())
                .unwrap_or(0);
            *score >= total.saturating_sub(1)
        })
        .count()
}
/// 在字节块里找所有出现位置。
fn find_all(haystack: &[u8], needle: &[u8]) -> Vec<usize> {
    // memchr::memmem 用 SIMD + Two-Way，和 Python `bytes.find()` 同级别。
    // 手写逐字节比较在上 GB 的扫描里慢一个数量级（实测 1404ms vs 414ms）。
    if needle.is_empty() || haystack.len() < needle.len() {
        return Vec::new();
    }
    memchr::memmem::find_iter(haystack, needle).collect()
}

/// 12 个受支持法术的定义。来源：Python `MAGIC_DEFS`。
pub const MAGIC_DEFS: [MagicDef; 12] = [
    MagicDef {
        id: "magic_portal",
        title: "魔法传送门",
        keys: &["magic_portal", "time", "use_mana", "radius", "stayin"],
        fields: &[
            ("time", "持续时间", "int", 240.0),
            ("use_mana", "法力消耗", "int", 2.0),
            ("radius", "放置范围", "int", 1.0),
        ],
    },
    MagicDef {
        id: "magic_light",
        title: "魔法之光",
        keys: &["magic_light", "time", "radius", "use_mana"],
        fields: &[
            ("time", "持续时间", "int", 180.0),
            ("radius", "放置范围", "int", 1.0),
            ("use_mana", "法力消耗", "int", 1.0),
        ],
    },
    MagicDef {
        id: "magic_forest",
        title: "魔法森林",
        keys: &["magic_forest", "count", "range", "use_mana"],
        fields: &[
            ("count", "生成数量", "int", 5.0),
            ("use_mana", "法力消耗", "int", 4.0),
        ],
    },
    MagicDef {
        id: "magic_compas",
        title: "魔法罗盘",
        keys: &["magic_compas", "time", "use_mana"],
        fields: &[
            ("time", "持续时间", "int", 180.0),
            ("use_mana", "法力消耗", "int", 10.0),
        ],
    },
    MagicDef {
        id: "magic_horn",
        title: "魔法号角",
        keys: &["magic_horn", "time", "use_mana", "create_sound"],
        fields: &[
            ("time", "持续时间", "int", 180.0),
            ("use_mana", "法力消耗", "int", 0.0),
        ],
    },
    MagicDef {
        id: "magic_imp",
        title: "召唤小鬼",
        keys: &["magic_imp", "use_mana", "count", "max_count"],
        fields: &[
            ("use_mana", "法力消耗", "int", 3.0),
            ("count", "召唤数量", "int", 10.0),
            ("max_count", "最大数量", "int", 20.0),
        ],
    },
    MagicDef {
        id: "magic_fireball",
        title: "火球术",
        keys: &[
            "magic_fireball",
            "healt",
            "radius",
            "count",
            "creature",
            "use_mana",
            "exclude_by_name",
        ],
        fields: &[
            ("healt", "伤害", "float", -1.8),
            ("radius", "爆炸半径", "int", 2.0),
            ("count", "火球数量", "int", 5.0),
            ("use_mana", "法力消耗", "int", 5.0),
        ],
    },
    MagicDef {
        id: "magic_icearrow",
        title: "冰箭术",
        keys: &[
            "magic_icearrow",
            "radius",
            "count",
            "creature",
            "healt",
            "use_mana",
            "speed",
            "time",
        ],
        fields: &[
            ("radius", "作用半径", "int", 2.0),
            ("count", "箭矢数量", "int", 5.0),
            ("healt", "伤害", "int", 15.0),
            ("use_mana", "法力消耗", "int", 5.0),
            ("time", "持续时间", "int", 5.0),
        ],
    },
    MagicDef {
        id: "magic_transform",
        title: "变形魔法",
        keys: &["magic_transform", "healt", "creature", "radius"],
        fields: &[
            ("healt", "效果强度", "int", 6.0),
            ("radius", "作用半径", "int", 2.0),
        ],
    },
    MagicDef {
        id: "magic_rain",
        title: "降雨魔法",
        keys: &["magic_rain", "use_mana"],
        fields: &[("use_mana", "法力消耗", "int", 3.0)],
    },
    MagicDef {
        id: "magic_collect",
        title: "收集魔法",
        keys: &["magic_collect", "use_mana", "time", "radius"],
        fields: &[
            ("use_mana", "法力消耗", "int", 3.0),
            ("time", "持续时间", "int", 6.0),
            ("radius", "收集半径", "int", 5.0),
        ],
    },
    MagicDef {
        id: "magic_explosion",
        title: "爆炸魔法",
        keys: &["magic_explosion", "use_mana", "radius", "attack"],
        fields: &[
            ("use_mana", "法力消耗", "int", 20.0),
            ("radius", "爆炸半径", "int", 2.0),
            ("attack", "攻击力", "int", 10.0),
        ],
    },
];

impl<'a, M: MemorySource> Game<'a, M> {
    /// 把某个法术字段改成新值。
    ///
    /// 写前按定义重算地址（不信调用方给的地址），写后读回；
    /// 不一致就回滚并返回错误。返回 (写入前, 写入后)。
    pub fn write_magic_field(
        &mut self,
        record: u32,
        magic_id: &str,
        field_name: &str,
        value: f64,
    ) -> Result<(f64, f64), String> {
        let def = MAGIC_DEFS
            .iter()
            .find(|entry| entry.id == magic_id)
            .ok_or_else(|| format!("未知法术 {magic_id}"))?;
        let field = def
            .fields
            .iter()
            .find(|entry| entry.0 == field_name)
            .ok_or_else(|| format!("{magic_id} 没有字段 {field_name}"))?;
        let key_index = def
            .keys
            .iter()
            .position(|key| *key == field_name)
            .ok_or_else(|| format!("{field_name} 不在键名表里"))?;
        if key_index == 0 {
            return Err("第一个键是法术 id，不能当字段写".to_string());
        }
        // 和原实现一致的范围守卫：超出就不写，免得把法术写坏。
        if !value.is_finite() {
            return Err("值不是有限数".to_string());
        }
        if value.abs() > 100000.0 {
            return Err("数值超出范围".to_string());
        }
        if field.2 != "float"
            && magic_id == "magic_light"
            && (field_name == "radius" || field_name == "light_radius")
        {
            let rounded = value.round();
            if !(1.0..=64.0).contains(&rounded) {
                return Err("魔法之光半径应在 1 ～ 64 之间".to_string());
            }
        }
        let address = record
            .wrapping_add((key_index as u32 - 1) * magic_offsets::PROP_STRIDE)
            .wrapping_add(magic_offsets::VALUE_OFF);
        // 校验记录还是那个记录：第一个键必须仍是法术 id
        let Some(head) = self.mem.read(record, def.keys[0].len() + 1).ok() else {
            return Err("记录头读取失败".to_string());
        };
        if head.len() < def.keys[0].len() || &head[..def.keys[0].len()] != def.keys[0].as_bytes() {
            return Err("记录已变化（键名不符），请重新扫描".to_string());
        }
        let before = if field.2 == "float" {
            let Some(bytes) = self.mem.read(address, 4).ok() else {
                return Err("读原值失败".to_string());
            };
            f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
        } else {
            let Some(bytes) = self.mem.read(address, 4).ok() else {
                return Err("读原值失败".to_string());
            };
            i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
        };
        let payload: [u8; 4] = if field.2 == "float" {
            (value as f32).to_le_bytes()
        } else {
            let rounded = value.round();
            if !(i32::MIN as f64..=i32::MAX as f64).contains(&rounded) {
                return Err(format!("{value} 超出 int 范围"));
            }
            (rounded as i32).to_le_bytes()
        };
        if self.mem.write(address, &payload).is_err() {
            return Err("写入失败".to_string());
        }
        let after = if field.2 == "float" {
            let Some(bytes) = self.mem.read(address, 4).ok() else {
                return Err("读回失败".to_string());
            };
            f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
        } else {
            let Some(bytes) = self.mem.read(address, 4).ok() else {
                return Err("读回失败".to_string());
            };
            i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as f64
        };
        let matched = if field.2 == "float" {
            (after - value).abs() <= 0.0001
        } else {
            after == value.round()
        };
        if !matched {
            let back: [u8; 4] = if field.2 == "float" {
                (before as f32).to_le_bytes()
            } else {
                (before as i32).to_le_bytes()
            };
            let _ = self.mem.write(address, &back);
            return Err(format!("读回不一致（写入 {value}，读回 {after}），已回滚"));
        }
        Ok((before, after))
    }
}

// ── 并行扫描 ────────────────────────────────────────────────────────
//
// `ReadProcessMemory` 是系统调用，多线程能真正并行；Python 受 GIL 限制
// 做不到这一点 —— 这是 Rust 相对它的真实优势。实测 4 线程比单线程快 1.9 倍。

/// 用 `threads` 个线程并行扫描法术参数。
#[cfg(windows)]
pub fn scan_magic_items_parallel(exe_name: &str, threads: usize) -> Result<Vec<MagicItem>, String> {
    use ctw_memory::LiveProcess;
    let probe = LiveProcess::attach(exe_name).map_err(|error| format!("附加失败: {error}"))?;
    let regions = probe.writable_private_regions();
    drop(probe);
    let regions: Vec<(u32, u32)> = regions
        .into_iter()
        .filter(|region| region.size <= 0x400000)
        .map(|region| (region.base, region.size))
        .collect();
    if regions.is_empty() {
        return Err("没有可扫描的私有堆区域".to_string());
    }
    let workers = threads.clamp(1, 16).min(regions.len());
    let mut slices: Vec<Vec<(u32, u32)>> = vec![Vec::new(); workers];
    let mut load = vec![0u64; workers];
    for region in regions {
        let mut pick = 0usize;
        for index in 1..workers {
            if load[index] < load[pick] {
                pick = index;
            }
        }
        slices[pick].push(region);
        load[pick] += region.1 as u64;
    }
    let exe = exe_name.to_string();
    let handles: Vec<_> = slices
        .into_iter()
        .filter(|slice| !slice.is_empty())
        .map(|slice| {
            let exe = exe.clone();
            std::thread::spawn(move || scan_region_slice(&exe, &slice))
        })
        .collect();
    let mut best: Vec<(&'static str, usize, u32, Vec<MagicField>)> = MAGIC_DEFS
        .iter()
        .map(|def| (def.id, 0, 0, Vec::new()))
        .collect();
    let mut first_error: Option<String> = None;
    for handle in handles {
        match handle.join() {
            Ok(Ok(items)) => {
                for (id, score, record, fields) in items {
                    if let Some(row) = best.iter_mut().find(|row| row.0 == id) {
                        if score > row.1 || (score == row.1 && record < row.2) {
                            row.1 = score;
                            row.2 = record;
                            row.3 = fields;
                        }
                    }
                }
            }
            Ok(Err(error)) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
            Err(_) => {
                if first_error.is_none() {
                    first_error = Some("扫描线程崩溃".to_string());
                }
            }
        }
    }
    let mut items: Vec<MagicItem> = Vec::new();
    for (id, score, record, fields) in best {
        if record == 0 || fields.is_empty() {
            continue;
        }
        let title = MAGIC_DEFS
            .iter()
            .find(|def| def.id == id)
            .map(|def| def.title)
            .unwrap_or(id);
        items.push(MagicItem {
            id,
            title,
            record,
            score,
            fields,
        });
    }
    if items.is_empty() {
        if let Some(error) = first_error {
            return Err(error);
        }
        return Err("没有定位到任何法术参数（可能未进入存档）".to_string());
    }
    Ok(items)
}

/// 一个线程负责的区域切片。
#[cfg(windows)]
fn scan_region_slice(
    exe: &str,
    slice: &[(u32, u32)],
) -> Result<Vec<(&'static str, usize, u32, Vec<MagicField>)>, String> {
    use ctw_memory::LiveProcess;
    let mut process = LiveProcess::attach(exe).map_err(|error| format!("附加失败: {error}"))?;
    let base = process.base;
    let game = Game::new(&mut process, base);
    let mut best: Vec<(&'static str, usize, u32, Vec<MagicField>)> = MAGIC_DEFS
        .iter()
        .map(|def| (def.id, 0, 0, Vec::new()))
        .collect();
    // 分块读比整区域一次读快（实测 4 线程 215ms vs 275ms）——
    // 单次 ReadProcessMemory 太大反而慢。块间留重叠避免关键字被切断。
    const CHUNK: u32 = 0x80000;
    const OVERLAP: u32 = 0x240;
    for (region_base, region_size) in slice.iter().copied() {
        let mut offset: u32 = 0;
        while offset < region_size {
            let take = CHUNK.min(region_size - offset);
            let at = region_base.wrapping_add(offset);
            if let Ok(bytes) = game.mem.read(at, take as usize) {
                for hit in find_all(&bytes, b"magic_") {
                    if hit > 0 && is_ident(bytes[hit - 1]) {
                        continue;
                    }
                    let record = at.wrapping_add(hit as u32);
                    for def in MAGIC_DEFS.iter() {
                        if let Some((addr, fields, score)) = game.try_magic_record(record, def) {
                            if let Some(row) = best.iter_mut().find(|row| row.0 == def.id) {
                                if score > row.1 || (score == row.1 && addr < row.2) {
                                    row.1 = score;
                                    row.2 = addr;
                                    row.3 = fields;
                                }
                            }
                        }
                    }
                }
            }
            if take <= OVERLAP {
                break;
            }
            offset += take - OVERLAP;
        }
    }
    Ok(best)
}
