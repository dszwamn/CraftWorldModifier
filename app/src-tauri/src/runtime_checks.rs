//! Shared read-only paths used by the map, basic values and compatibility report.
use super::{map_dimensions, map_source_unchanged, Basics, MapDimensions};
use ctw_game::Game;
use ctw_memory::MemorySource;
use serde_json::{json, Value};

pub(super) struct Layers {
    pub front: Vec<i64>,
    pub w2: Vec<i64>,
    pub bg: Vec<i64>,
    pub water: Vec<i64>,
    pub explored: Vec<i64>,
}

// The status check must fail on the same truncated rows as the map view.
// Do not touch the last displayed map or request any object scans here.
pub(super) fn read_layers<M: MemorySource>(
    process: &mut M,
    base: u32,
    dims: MapDimensions,
) -> Result<Layers, String> {
    let (data, _, width, height, _, _) = dims;
    let count = width
        .checked_mul(height)
        .filter(|v| (1..=200_000).contains(v))
        .ok_or("地图尺寸超出支持范围")? as usize;
    let stride = width as u32 * 32;
    let mut layers = Layers {
        front: Vec::with_capacity(count),
        w2: Vec::with_capacity(count),
        bg: Vec::with_capacity(count),
        water: Vec::with_capacity(count),
        explored: Vec::with_capacity(count),
    };
    let game = Game::new(process, base);
    // 逐行读取在 WOW64 进程上会放大 ReadProcessMemory 的调用开销。
    // 分块后仍按同样的 32 字节格解析，但把调用次数从“行数”降到每 64 行一次。
    const ROW_CHUNK: u32 = 64;
    let mut row = 0u32;
    while row < height as u32 {
        let rows = ROW_CHUNK.min(height as u32 - row);
        let address = data
            .checked_add(row.checked_mul(stride).ok_or("地图行地址越界")?)
            .ok_or("地图行地址越界")?;
        let byte_count = stride
            .checked_mul(rows)
            .ok_or("地图分块大小越界")? as usize;
        let mut append = |payload: &[u8]| {
            for cell in payload.chunks_exact(32) {
                let flags = i32::from_le_bytes(cell[8..12].try_into().unwrap());
                layers.front.push(u16::from_le_bytes([cell[0], cell[1]]) as i64);
                layers.w2.push(u16::from_le_bytes([cell[2], cell[3]]) as i64);
                layers.bg.push(flags as i64);
                layers.water.push(cell[12] as i64);
                layers.explored.push(i64::from(flags & 2 == 0));
            }
        };
        if let Some(payload) = game
            .peek_bytes(address, byte_count)
            .filter(|bytes| bytes.len() == byte_count)
        {
            append(&payload);
        } else {
            // Mocked snapshots and a few older readers expose each row as a
            // separate readable range. Preserve their precise row diagnostics.
            for single in 0..rows {
                let row_number = row + single + 1;
                let row_address = data
                    .checked_add(row_number.saturating_sub(1).checked_mul(stride).ok_or("地图行地址越界")?)
                    .ok_or("地图行地址越界")?;
                let payload = game
                    .peek_bytes(row_address, stride as usize)
                    .filter(|bytes| bytes.len() == stride as usize)
                    .ok_or_else(|| format!("地图第 {row_number} 行读取不完整，共 {height} 行，请刷新"))?;
                append(&payload);
            }
        }
        row += rows;
    }
    Ok(layers)
}

pub(super) fn read_basics_from<M: MemorySource>(
    process: &mut M,
    base: u32,
    pid: u32,
    image: Option<&str>,
) -> Basics {
    let mut game = Game::new(process, base);
    let identity = |game: &Game<'_, M>| {
        [game.reads.world, game.reads.game].map(|key| game.peek_i32(base.wrapping_add(key)))
    };
    let before = identity(&game);
    let gold = game.read_gold(image);
    let layout = match game.layout.v2 {
        Some(_) if game.reads.steam.is_some() => game.reads.steam.map(|id| {
            if ctw_memory::supports_steam_write(Some(id)) {
                format!("Steam {id} · 可编辑")
            } else {
                format!("Steam {id} · 只读")
            }
        }),
        Some(true) => Some("v2".to_string()),
        Some(false) => Some("v1".to_string()),
        None => None,
    };
    let mana = game.read_mana_pair(image);
    let xp = game.read_xp_window(image);
    let timer = game.read_timer_seconds(image);
    if game.reads.steam.is_some() && before != identity(&game) {
        return Basics::unavailable(Some(pid), "读取期间世界已变化，请刷新".into());
    }
    let mut errors = Vec::new();
    if gold.is_none() {
        errors.push("金币读取或校验失败".into());
    }
    if mana.is_none() {
        errors.push("法力或上限无法确认".into());
    }
    let range = xp.and_then(|(xp, _, start, next)| start.filter(|v| *v <= xp && xp < next));
    if xp.is_none() {
        errors.push("经验或等级不可读".into());
    } else if game.reads.steam.is_some() && range.is_none() {
        errors.push("本级经验区间未确认".into());
    }
    if timer.is_none() {
        errors.push("波次倒计时暂不可读".into());
    }
    Basics {
        ok: errors.is_empty(),
        world_session: None,
        gold_restore: None,
        mana_restore: None,
        pid: Some(pid),
        base: Some(base),
        layout,
        gold,
        mana_current: mana.map(|(current, _)| current),
        mana_max: mana.map(|(_, maximum)| maximum),
        xp: xp.map(|(value, _, _, _)| value),
        level: xp.map(|(_, level, _, _)| level),
        level_start_xp: range,
        xp_next: xp.map(|(_, _, _, next)| next).filter(|v| *v > 0),
        timer_seconds: timer,
        errors,
    }
}

impl Basics {
    pub(super) fn unavailable(pid: Option<u32>, error: String) -> Self {
        Self {
            pid,
            errors: vec![error],
            ..Self::default()
        }
    }
}

// A working speed object must not prevent a retry after a failed clock lookup.
pub(super) fn cached_time_sources<M: MemorySource>(
    process: &mut M,
    base: u32,
    pid: u32,
    cached: super::TimeCache,
) -> (Option<u32>, Option<u32>) {
    let (_, daytime, speed) = cached
        .filter(|row| row.0 == pid)
        .unwrap_or((pid, None, None));
    let game = Game::new(process, base);
    let day = daytime.filter(|a| {
        game.peek_i32(*a) == Some(base.wrapping_add(game.reads.daytime) as i32)
            && game.read_time_state(*a).is_some()
    });
    let speed = if game.reads.steam.is_some() {
        game.peek_i32(base.wrapping_add(game.reads.game))
            .filter(|p| ctw_game::valid_runtime_pointer(*p))
            .map(|p| p as u32)
    } else {
        speed.filter(|a| {
            game.peek_i32(*a)
                == Some(base.wrapping_add(ctw_game::game_offsets::V1_GAME_VTABLE_RVA) as i32)
        })
    };
    (day, speed.filter(|a| game.read_game_speed(*a).is_some()))
}

fn check(key: &str, label: &str, result: Result<String, String>) -> Value {
    let ok = result.is_ok();
    let detail = result.unwrap_or_else(|e| e);
    json!({
        "key": key, "label": label, "state": if ok {"ok"} else {"error"},
        "verification": if ok {"已验证"} else {"读取失败"},
        "detail": detail.trim_end_matches("（可能未进入存档）")
    })
}

fn report(pid: u32, checks: Vec<Value>, basics: Option<Basics>) -> Value {
    let errors: Vec<_> = checks
        .iter()
        .filter(|row| row["state"] != "ok")
        .map(|row| &row["detail"])
        .collect();
    json!({
        "checked_pid":pid, "ok":errors.is_empty(),
        "summary":format!("只读检查 {} / {} 项通过", checks.len()-errors.len(),checks.len()),
        "checks": checks, "errors":errors, "basics":basics,
        "write_policy":super::get_write_safety_status(),
    })
}

pub(super) fn inspect(
    source: Result<&mut ctw_memory::LiveProcess, &mut ctw_memory::MemError>,
) -> Value {
    match source {
        Err(error) => report(
            0,
            vec![check(
                "process",
                "游戏进程",
                Err(format!("未连接游戏进程: {error}")),
            )],
            None,
        ),
        Ok(process) => {
            let (base, pid, image) = (process.base, process.pid, process.image_path());
            inspect_from(process, base, pid, image.as_deref())
        }
    }
}

fn inspect_from<M: MemorySource>(
    process: &mut M,
    base: u32,
    pid: u32,
    image: Option<&str>,
) -> Value {
    let mut checks = vec![
        check(
            "process",
            "游戏进程",
            Ok(format!("已连接到 {}（PID {pid}）", super::GAME_EXE)),
        ),
        check(
            "module",
            "游戏模块",
            if process.read(base, 2).is_ok_and(|b| b == b"MZ") {
                Ok(format!(
                    "{} 模块头已确认（基址 0x{base:X}）",
                    super::GAME_EXE
                ))
            } else {
                Err("模块头校验失败".into())
            },
        ),
    ];
    let before = map_dimensions(process, base);
    let mut game = Game::new(process, base);
    let mut population = None;
    let mut inventory = None;
    let items = game.read_inventory(image).and_then(|scan| {
        if scan.items.is_empty() {
            return Err("资源目录尚未加载".into());
        }
        let stocked = scan.items.iter().filter(|row| row.qty > 0).count();
        let mut sample = json!({"slots":scan.table.count,"stocked":stocked});
        let detail = if let Some(why) = crate::hidden_catalog::warning(&scan) {
            sample["skipped"] = json!(scan.skipped());
            sample["skipped_indices"] = json!(scan.examples);
            format!("{stocked} 项有库存。{why}")
        } else {
            format!("{} 个资源槽，{stocked} 项有库存", scan.items.len())
        };
        inventory = Some(sample);
        Ok(detail)
    });
    // Capture counts at the time each check runs. Skipped records must not
    // silently look like a smaller, otherwise healthy roster.
    let dwarves = game.read_dwarf_roster(image).and_then(|roster| {
        let confirmed = roster.rows.len();
        let skipped = roster.skipped();
        let on_map = before.as_ref().ok().map(|&(_, _, width, height, w, h)| {
            let (cw, ch) = (w / width as f32, h / height as f32);
            roster
                .rows
                .iter()
                .filter(|d| {
                    (0..width).contains(&((d.x / cw).floor() as i32))
                        && (0..height).contains(&((d.y / ch).floor() as i32))
                })
                .count()
        });
        population = Some(json!({
            "entries": confirmed + skipped, "confirmed": confirmed, "skipped": skipped,
            "on_map": on_map, "invalid_entries": roster.invalid_entries,
            "invalid_positions": roster.invalid_positions,
            "invalid_attributes": roster.invalid_attributes,
        }));
        if skipped > 0 {
            return Err(roster.summary());
        }
        Ok(format!("已确认 {confirmed} 位矮人"))
    });
    let basics = read_basics_from(process, base, pid, image);
    let map = before.clone().and_then(|dims| {
        let layers = read_layers(process, base, dims)?;
        Ok(format!(
            "{} × {}，五组数据各 {} 格",
            dims.2,
            dims.3,
            layers.front.len()
        ))
    });
    // Refuse a mixed report if a map appears, disappears or switches mid-read.
    let dims = before.as_ref().ok().copied();
    let changed = match before {
        Ok(dims) => !map_source_unchanged(process, base, dims),
        Err(_) => map_dimensions(process, base).is_ok(),
    };
    let stable = |result| {
        if changed {
            Err("检查期间地图已变化，请重新检查".to_string())
        } else {
            result
        }
    };
    checks.push(check("resource_vector", "库存", stable(items)));
    checks.push(check("dwarf_vector", "矮人名单", stable(dwarves)));
    checks.push(check("map", "地图图层", stable(map)));
    checks.push(check(
        "basics",
        "基础数值",
        stable(if basics.ok {
            Ok("金币、法力、经验和波次倒计时可读".into())
        } else {
            Err(basics.errors.join("，"))
        }),
    ));
    let mut report = report(pid, checks, (!changed).then_some(basics));
    if !changed {
        if let Some((data, root, width, height, w, h)) = dims {
            use std::hash::{BuildHasher, RandomState};
            static KEYS: std::sync::OnceLock<RandomState> = std::sync::OnceLock::new();
            let key = KEYS.get_or_init(RandomState::new).hash_one((
                pid,
                data,
                root,
                width,
                height,
                w.to_bits(),
                h.to_bits(),
            ));
            report["sample"] = json!({"map_key":format!("{key:016x}"),"width":width,"height":height,
                "roster":population,"inventory":inventory});
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_game::{dwarf_offsets, item_offsets, offsets, read_layout::ReadLayout};
    use ctw_memory::{MockMemory, STEAM_27313933};

    const BASE: u32 = 0x400000;
    const WORLD: u32 = 0x88000000;
    const GAME: u32 = 0x89000000;
    const LEVEL: u32 = 0x8a000000;
    const TABLE: u32 = 0x8b000000;
    const WAVES: u32 = 0x8c000000;
    const BLOCKS: u32 = 0x8d000000;
    const ITEMS: u32 = 0x8e000000;
    const ROSTER: u32 = 0x8f000000;

    struct Sample(MockMemory);
    impl MemorySource for Sample {
        fn read_build(&self) -> Option<u32> {
            Some(STEAM_27313933)
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.0.read(addr, len)
        }
        fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
            panic!("unexpected write")
        }
    }
    fn sample() -> Sample {
        let layout = ReadLayout::for_build(Some(STEAM_27313933));
        let mut m = MockMemory::new();
        m.map(BASE, b"MZ".to_vec());
        for (address, value) in [
            (BASE + layout.world, WORLD),
            (BASE + layout.game, GAME),
            (BASE + layout.levels, LEVEL),
            (BASE + layout.workers, ROSTER),
            (BASE + layout.waves, WAVES),
            (GAME + 0x30, WORLD),
            (WORLD + layout.blocks, BLOCKS),
            (WORLD + layout.size, 2),
            (WORLD + layout.size + 4, 2),
            (WORLD + 0x488, 60),
            (WORLD + item_offsets::ARR_START, ITEMS),
            (WORLD + item_offsets::ARR_END, ITEMS + layout.resource_size),
            (ROSTER + dwarf_offsets::V1_VEC_START, ROSTER + 0x500),
            (ROSTER + dwarf_offsets::V1_VEC_END, ROSTER + 0x500),
            (GAME + offsets::V1_MANA_CUR_OFF, 0),
            (GAME + offsets::V1_MANA_CUR_OFF + offsets::MANA_KEY_DELTA, 0),
            (GAME + offsets::V1_MANA_MAX_OFF, 200f32.to_bits()),
            (GAME + offsets::V1_MANA_MAX_OFF + offsets::MANA_KEY_DELTA, 0),
            (LEVEL + offsets::XP_LEVEL, 2),
            (LEVEL + offsets::XP_VALUE, 150),
            (LEVEL + offsets::XP_TABLE, TABLE),
            (TABLE + 16, 100),
            (TABLE + 28, 200),
            (WAVES + super::super::MW_COUNTDOWN_OFF, 45.5f32.to_bits()),
            (WAVES + super::super::MW_PORTAL_BEGIN_OFF, 0x7ffffff0),
            (WAVES + super::super::MW_PORTAL_END_OFF, 0x80000020),
            (WAVES + super::super::MW_WAVE_BEGIN_OFF, 0x90000000),
            (WAVES + super::super::MW_WAVE_END_OFF, 0x90000004),
        ] {
            m.map(address, value.to_le_bytes().to_vec());
        }
        let mut slot = vec![0; layout.resource_size as usize];
        let id = item_offsets::NAME_EN as usize;
        slot[id..id + 5].copy_from_slice(b"money");
        slot[id + 16] = 5;
        slot[id + 20] = 15;
        m.map(ITEMS, slot);
        let mut row = vec![0; 64];
        row[0..4].copy_from_slice(&[1, 0, 255, 255]);
        row[8] = 2;
        row[12] = 7;
        m.map(BLOCKS, row);
        Sample(m)
    }
    fn inspect_sample(sample: &mut Sample) -> Value {
        inspect_from(sample, BASE, 81, None)
    }

    #[test]
    fn cached_daytime_and_speed_expire_independently() {
        let layout = ReadLayout::for_build(Some(STEAM_27313933));
        let mut m = sample();
        let day = BLOCKS + 0x2000;
        let cache = Some((81, Some(day), Some(0x123456)));
        m.0.map(day, (BASE + layout.daytime).to_le_bytes().to_vec());
        let mut clock = 123u32.to_le_bytes().to_vec();
        for v in [100.0f32, 300.0, 330.0, 360.0, 560.0, 590.0, 620.0] {
            clock.extend_from_slice(&v.to_le_bytes());
        }
        m.0.map(day + ctw_game::time_offsets::DAY_COUNT, clock);
        assert_eq!(
            cached_time_sources(&mut m, BASE, 81, cache),
            (Some(day), None)
        );
        m.0.map(GAME + ctw_game::game_offsets::SPEED_ACTIVE, vec![0; 20]);
        assert_eq!(
            cached_time_sources(&mut m, BASE, 81, cache),
            (Some(day), Some(GAME))
        );
        assert_eq!(
            cached_time_sources(&mut m, BASE, 82, cache),
            (None, Some(GAME))
        );
        m.0.write(day, &0u32.to_le_bytes()).unwrap();
        assert_eq!(
            cached_time_sources(&mut m, BASE, 81, cache),
            (None, Some(GAME))
        );
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn historical_map_and_synthetic_roster_replay() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/research/portal-clean-room-20261026");
        let layout = ReadLayout::for_build(Some(STEAM_27313933));
        let mut m = sample();
        let data = BLOCKS + 0x100000;
        for (address, value) in [
            (WORLD + layout.size, 230),
            (WORLD + layout.size + 4, 100),
            (WORLD + layout.blocks, data),
        ] {
            m.0.write(address, &value.to_le_bytes()).unwrap();
        }
        for (path, counts) in [
            (
                "deletion-20261026/pre_delete_map_tiles.bin",
                [868, 1346, 23000, 16644],
            ),
            (
                "deletion-20261026/post_delete_recheck_map_tiles.bin",
                [749, 1132, 23000, 16655],
            ),
            ("reentry-20261026/map_tiles.bin", [844, 1304, 22828, 16655]),
        ] {
            let bytes = std::fs::read(root.join(path)).unwrap();
            assert_eq!(bytes.len(), 23000 * 32);
            let mut capture = Sample(MockMemory::new());
            for (addr, payload) in m.0.snapshot() {
                capture.0.map(addr, payload);
            }
            capture.0.map(data, bytes);
            let dims = map_dimensions(&mut capture, BASE).unwrap();
            let layers = read_layers(&mut capture, BASE, dims).unwrap();
            assert_eq!(
                [
                    layers.front.iter().filter(|v| **v != 65535).count(),
                    layers.w2.iter().filter(|v| **v != 65535).count(),
                    layers.explored.iter().filter(|v| **v == 1).count(),
                    layers.water.iter().filter(|v| **v != 0).count(),
                ],
                counts
            );
            let doctor = inspect_from(&mut capture, BASE, 789, None);
            assert_eq!(doctor["ok"], true);
            eprintln!("history: {path}, 23000 cells, five arrays, counts={counts:?}");
            if path.starts_with("reentry") && std::env::var_os("CTW_UI_FIXTURES").is_some() {
                let mut sections = super::super::preflight_sections(
                    &doctor,
                    &json!({"ok":true,"slots":[]}),
                    true,
                    true,
                );
                sections["doctor"] = doctor;
                sections["ok"] = json!(true);
                sections["connection"] = json!({"connected":true,"pid":789});
                sections["fingerprint"] = json!({"recognized":true,"runtime_read_only":true,"build_id":"27313933","edition":"Steam 27313933 · 离线样本"});
                let baseline = super::super::baseline_from_checks(
                    json!({"connected_pid":789}),
                    &sections["doctor"],
                    Some(789),
                );
                let mut terrain =
                    crate::portal_terrain::profile(&layers, 230, 100, Some(1000), Some(1000));
                terrain["pid"] = json!(789);
                terrain["signature"] = json!("historical-230x100");
                let mut waves = super::super::read_waves_from(&mut capture, BASE).unwrap();
                waves["pid"] = json!(789);
                waves["signature"] = terrain["signature"].clone();
                let mut game = ctw_game::Game::new(&mut capture, BASE);
                let xp = super::super::xp_control::read(&mut game, None).unwrap();
                let xp = super::super::xp_state_report(&xp, 789, None);
                assert_eq!(xp["progress_percent"], 50.0);
                let event = super::super::wave_event_report(Ok(waves));
                assert_eq!(event["state"], "未读取");
                assert_eq!(event["ok"], false);
                assert_eq!(event["partial_read"], true);
                assert_eq!(event["detail"]["countdown"], 45.5);
                println!(
                    "CTW_RUNTIME={}",
                    json!({"report":sections,"event":event,"terrain":terrain,"baseline":baseline,
                        "xp":xp,"locks":super::super::get_timer_locks(),"layers":{
                        "front":layers.front,"w2":layers.w2,"bg":layers.bg,"water":layers.water,"explored":layers.explored
                    }})
                );
            }
        }
    }

    #[test]
    fn missing_map_row_fails_with_valid_header_and_preserves_other_fields() {
        let mut m = sample();
        let doctor = inspect_sample(&mut m);
        assert_eq!(doctor["summary"], "只读检查 5 / 6 项通过", "{doctor}");
        assert_eq!(doctor["checks"][4]["state"], "error");
        assert!(doctor["checks"][4]["detail"]
            .as_str()
            .unwrap()
            .contains("第 2 行"));
        assert_eq!(doctor["basics"]["level_start_xp"], 100);
        let sections = super::super::preflight_sections(&doctor, &json!({}), true, true);
        assert_eq!(sections["runtime_capabilities_state"], "3 / 4 项可读");
        assert_eq!(sections["runtime_capabilities"]["map"], "读取失败");
        assert_eq!(sections["runtime_capabilities"]["basics"], "可读");
    }

    #[test]
    fn complete_map_zero_stock_and_empty_roster_are_valid() {
        let mut m = sample();
        m.0.map(BLOCKS + 64, vec![0; 64]);
        let dims = map_dimensions(&mut m, BASE).unwrap();
        let layers = read_layers(&mut m, BASE, dims).unwrap();
        assert_eq!(layers.front, [1, 0, 0, 0]);
        assert_eq!(layers.w2, [65535, 0, 0, 0]);
        assert_eq!(layers.bg, [2, 0, 0, 0]);
        assert_eq!(layers.water, [7, 0, 0, 0]);
        assert_eq!(layers.explored, [0, 1, 1, 1]);
        let doctor = inspect_sample(&mut m);
        let sections = super::super::preflight_sections(&doctor, &json!({}), true, true);
        assert_eq!(doctor["ok"], true, "{doctor}");
        assert_eq!(doctor["summary"], "只读检查 6 / 6 项通过");
        assert_eq!(sections["runtime_capabilities_state"], "4 / 4 项可读");
        assert_eq!(doctor["basics"]["gold"], 0);
        assert_eq!(doctor["sample"]["roster"]["entries"], 0);
        assert_eq!(doctor["sample"]["roster"]["on_map"], 0);
        assert_eq!(
            doctor["sample"]["inventory"],
            json!({"stocked":0,"slots":1})
        );
        assert_eq!(doctor["sample"], inspect_sample(&mut m)["sample"]);
        assert_ne!(
            doctor["sample"]["map_key"],
            inspect_from(&mut m, BASE, 82, None)["sample"]["map_key"]
        );
        assert_eq!(doctor["basics"]["mana_current"].as_f64(), Some(0.0));
        assert_eq!(doctor["basics"]["xp_next"], 200);
        assert_eq!(doctor["basics"]["timer_seconds"], 45.5);
        let waves = super::super::read_waves_from(&mut m, BASE).unwrap();
        assert_eq!(waves["countdown"], doctor["basics"]["timer_seconds"]);
        assert_eq!(waves["wave_count"], 1);
        assert_eq!(waves["portal_count"], 2);
        let text = super::super::preflight_report_text(&json!({
            "doctor":doctor,"runtime_capabilities_state":sections["runtime_capabilities_state"]
        }));
        for expected in [
            "4 / 4",
            "1 个资源槽，0 项有库存",
            "0 位矮人",
            "五组数据各 4 格",
            "基础数值",
        ] {
            assert!(text.contains(expected), "{text}");
        }
    }

    #[test]
    fn mod_resource_gap_is_reported_without_disabling_the_world() {
        let mut m = sample();
        m.0.map(BLOCKS + 64, vec![0; 64]);
        let layout = ReadLayout::for_build(m.read_build());
        let end = ITEMS + 2 * layout.resource_size;
        m.0.write(WORLD + item_offsets::ARR_END, &end.to_le_bytes())
            .unwrap();
        m.0.map(
            ITEMS + layout.resource_size,
            vec![0; layout.resource_size as usize],
        );
        let doctor = inspect_sample(&mut m);
        assert_eq!(doctor["ok"], true, "{doctor}");
        assert_eq!(doctor["sample"]["inventory"]["slots"], 2);
        assert_eq!(doctor["sample"]["inventory"]["skipped_indices"], json!([1]));
        assert_eq!(doctor["basics"]["gold"], 0);
        assert!(doctor["checks"].to_string().contains("跳过 1 项"));
    }

    #[test]
    fn incomplete_roster_is_reported_even_if_no_workers_are_confirmed() {
        let worker: u32 = 0x90000000;
        for complete in [false, true] {
            let mut m = sample();
            m.0.map(BLOCKS + 64, vec![0; 64]);
            let list = [0, worker, worker, worker + 0x2000, worker + 0x4000];
            let end = ROSTER + 0x500 + list.len() as u32 * 4;
            m.0.write(ROSTER + dwarf_offsets::V1_VEC_END, &end.to_le_bytes())
                .unwrap();
            m.0.map(
                ROSTER + 0x500,
                list.into_iter().flat_map(u32::to_le_bytes).collect(),
            );
            for entry in [worker, worker + 0x2000] {
                for coord in [dwarf_offsets::DWARF_X, dwarf_offsets::DWARF_Y] {
                    m.0.map(entry + coord, 1f32.to_le_bytes().to_vec());
                }
            }
            if complete {
                let layout = ReadLayout::for_build(Some(STEAM_27313933));
                m.0.map(worker + layout.gender, 0i32.to_le_bytes().to_vec());
            }
            let doctor = inspect_sample(&mut m);
            let confirmed = usize::from(complete);
            let expected = json!({
                "entries":5, "confirmed":confirmed, "on_map":confirmed, "skipped":5-confirmed,
                "invalid_entries":2, "invalid_positions":1, "invalid_attributes":2-confirmed,
            });
            assert_eq!(doctor["sample"]["roster"], expected);
            assert_eq!(doctor["ok"], false);
            assert_eq!(doctor["summary"], "只读检查 5 / 6 项通过");
            assert_eq!(doctor["checks"][3]["key"], "dwarf_vector");
            assert_eq!(doctor["checks"][3]["state"], "error");
            let sections = super::super::preflight_sections(&doctor, &json!({}), true, true);
            assert_eq!(sections["runtime_capabilities"]["dwarves"], "读取失败");
            assert_eq!(sections["runtime_capabilities_state"], "3 / 4 项可读");
            assert_eq!(doctor["sample"]["inventory"]["stocked"], 0);
        }
    }

    #[test]
    fn rule_status_distinguishes_unknown_and_inactive_locks() {
        let status = super::super::get_timer_locks();
        assert_eq!(status["mana_reserve"]["enabled"], false);
        assert_eq!(status["mana_reserve"]["low_percent"], 30.0);
        assert_eq!(status["mana_reserve"]["restore_percent"], 80.0);
        for key in [
            "gold",
            "mana",
            "mana_max",
            "xp",
            "game_time",
            "game_speed",
            "countdown",
        ] {
            assert_eq!(status["locks"][key]["enabled"], false);
            assert!(status["locks"][key]["target"].is_null());
        }
        assert!(status["pandora_supported"].is_boolean());
    }

    #[test]
    fn rules_and_basics_share_the_same_confirmed_level_range() {
        let mut m = sample();
        let read = |m: &mut Sample| {
            let mut game = ctw_game::Game::new(m, BASE);
            super::super::xp_control::read(&mut game, None)
        };
        let state = read(&mut m).unwrap();
        assert_eq!((state.xp, state.start, state.next), (150, 100, 200));
        assert!(!state.target_supported);
        for xp in [99i32, 200] {
            m.0.write(LEVEL + offsets::XP_VALUE, &xp.to_le_bytes())
                .unwrap();
            assert_eq!(read(&mut m).unwrap_err(), "本级经验区间未确认");
            let report = inspect_sample(&mut m);
            assert!(report["basics"]["level_start_xp"].is_null());
            assert_eq!(report["basics"]["xp"], xp);
        }
    }

    #[test]
    fn bad_timer_fails_one_category_without_hiding_gold_or_level() {
        let mut m = sample();
        m.0.map(BLOCKS + 64, vec![0; 64]);
        m.0.write(
            WAVES + super::super::MW_COUNTDOWN_OFF,
            &(-1f32).to_le_bytes(),
        )
        .unwrap();
        let doctor = inspect_sample(&mut m);
        assert_eq!(doctor["ok"], false);
        assert_eq!(doctor["basics"]["gold"], 0);
        assert_eq!(doctor["basics"]["level"], 2);
        assert!(doctor["basics"]["timer_seconds"].is_null());
        assert!(super::super::read_waves_from(&mut m, BASE).unwrap()["countdown"].is_null());
        assert_eq!(doctor["checks"][5]["detail"], "波次倒计时暂不可读");
        assert_eq!(doctor["summary"], "只读检查 5 / 6 项通过");
    }

    #[test]
    fn changing_world_discards_all_cross_section_results() {
        struct Reload(Sample, std::cell::Cell<bool>);
        impl MemorySource for Reload {
            fn read_build(&self) -> Option<u32> {
                Some(STEAM_27313933)
            }
            fn read(&self, a: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
                if a == BLOCKS + 64 {
                    self.1.set(true);
                }
                if self.1.get() && a == GAME + 0x30 {
                    return Ok((WORLD + 0x2000).to_le_bytes().to_vec());
                }
                self.0.read(a, n)
            }
            fn write(&mut self, _: u32, _: &[u8]) -> ctw_memory::Result<()> {
                panic!("unexpected write")
            }
        }
        let mut src = sample();
        src.0.map(BLOCKS + 64, vec![0; 64]);
        let doctor = inspect_from(&mut Reload(src, false.into()), BASE, 81, None);
        assert_eq!(doctor["summary"], "只读检查 2 / 6 项通过");
        assert!(doctor["basics"].is_null());
        assert!(doctor.get("sample").is_none());
        assert!(!doctor.to_string().contains("45.5"));
        assert_eq!(doctor["errors"].as_array().unwrap().len(), 4);
    }
}
