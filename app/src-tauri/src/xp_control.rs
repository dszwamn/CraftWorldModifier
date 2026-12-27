use ctw_memory::MemorySource;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct XpState {
    pub xp: i32,
    pub level: i32,
    pub start: i32,
    pub next: i32,
    pub thresholds: Vec<i32>,
    pub target_supported: bool,
}

pub(super) fn read<M: MemorySource>(
    game: &mut ctw_game::Game<'_, M>,
    image: Option<&str>,
) -> Result<XpState, String> {
    let v2 = game.detect_v2(image);
    let (xp, level, start, next) = game.read_xp_window(image).ok_or("经验对象未读取到")?;
    let start = start.or_else(|| (level == 1).then_some(0));
    if !start
        .is_some_and(|first| first >= 0 && (level == 1) == (first == 0) && first <= xp && xp < next)
    {
        return Err("本级经验区间未确认".into());
    }
    if xp < 0 || level < 1 || next <= 0 {
        return Err("经验数值校验失败".into());
    }
    let mut state = XpState {
        xp,
        level,
        start: start.unwrap_or(0),
        next,
        thresholds: vec![0],
        target_supported: false,
    };
    if v2 {
        return Ok(state);
    }
    let pointer = game
        .peek_i32(game.base.wrapping_add(game.reads.levels))
        .filter(|value| ctw_game::valid_runtime_pointer(*value));
    let Some(table) = pointer
        .and_then(|ptr| game.peek_i32((ptr as u32).wrapping_add(ctw_game::offsets::XP_TABLE)))
        .filter(|value| ctw_game::valid_runtime_pointer(*value))
    else {
        return Ok(state);
    };
    let mut previous = 0;
    let mut ended = false;
    for index in 1..1000u32 {
        let Some(value) = game.peek_i32((table as u32).wrapping_add(index * 12 + 4)) else {
            break;
        };
        if value <= previous {
            ended = true;
            break;
        }
        state.thresholds.push(value);
        previous = value;
    }
    let index = level as usize;
    if index >= state.thresholds.len()
        || state.thresholds[index] != next
        || start.is_some_and(|first| first != state.thresholds[index - 1])
    {
        state.thresholds.clear();
        return Ok(state);
    }
    state.start = state.thresholds[index - 1];
    state.next = state.thresholds[index];
    state.target_supported = ended;
    Ok(state)
}

pub(super) fn target(state: &XpState, action: &str, value: Option<f64>) -> Result<i32, String> {
    match action {
        "next" => Ok(state.next),
        "next_minus_one" => Ok(state.start.max(state.next - 1)),
        "level_start" => Ok(state.start),
        "progress" => {
            let percent = value
                .filter(|v| v.is_finite() && (0.0..=99.0).contains(v))
                .ok_or("经验进度需在 0% 到 99% 之间")?;
            let xp = (state.start as f64 + (state.next - state.start) as f64 * percent / 100.0)
                .round_ties_even() as i32;
            Ok(xp.min(state.next - 1))
        }
        "set" => {
            let xp = value
                .filter(|v| v.is_finite() && (0.0..=i32::MAX as f64).contains(v))
                .ok_or("目标经验无效")?;
            Ok(xp as i32)
        }
        "level" | "add_levels" | "max_level" => {
            if !state.target_supported {
                return Err("当前版本尚未定位完整等级表，只支持本级进度与下一等级操作".into());
            }
            let max = state.thresholds.len() - 1;
            let desired = if action == "max_level" {
                max as i64
            } else {
                let number = value
                    .filter(|v| {
                        v.is_finite()
                            && v.fract() == 0.0
                            && *v >= i32::MIN as f64
                            && *v <= i32::MAX as f64
                    })
                    .ok_or("目标等级无效")? as i64;
                if action == "add_levels" {
                    i64::from(state.level) + number
                } else {
                    number
                }
            };
            if desired < 1 || desired > max as i64 {
                return Err(format!("目标等级需在 1 到 {max} 之间"));
            }
            Ok(state.thresholds[desired as usize - 1])
        }
        _ => Err("未知经验进度操作".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::{read, target};
    use ctw_memory::MockMemory;

    fn fixture(terminator: Option<i32>) -> MockMemory {
        let base = 0x100000u32;
        let object = 0x300000u32;
        let table = 0x400000u32;
        let mut memory = MockMemory::new();
        memory.map(
            base + ctw_game::offsets::V1_XP_OFFSET,
            object.to_le_bytes().to_vec(),
        );
        let mut obj = vec![0u8; 0x18];
        obj[12..16].copy_from_slice(&2i32.to_le_bytes());
        obj[16..20].copy_from_slice(&150i32.to_le_bytes());
        obj[20..24].copy_from_slice(&table.to_le_bytes());
        memory.map(object, obj);
        let mut entries = vec![0u8; if terminator.is_some() { 52 } else { 40 }];
        entries[16..20].copy_from_slice(&100i32.to_le_bytes());
        entries[28..32].copy_from_slice(&200i32.to_le_bytes());
        if let Some(end) = terminator {
            entries[40..44].copy_from_slice(&end.to_le_bytes());
        }
        memory.map(table, entries);
        memory
    }

    #[test]
    fn uses_cumulative_thresholds_for_progress_and_levels() {
        let mut memory = fixture(Some(0));
        let mut game = ctw_game::Game::new(&mut memory, 0x100000);
        let state = read(&mut game, Some("CraftTheWorld")).unwrap();
        assert_eq!(
            (state.start, state.next, state.target_supported),
            (100, 200, true)
        );
        assert_eq!(target(&state, "progress", Some(25.0)).unwrap(), 125);
        assert_eq!(target(&state, "level_start", None).unwrap(), 100);
        assert_eq!(target(&state, "level", Some(2.0)).unwrap(), 100);
        assert!(target(&state, "level", Some(3.0)).is_err());
    }

    #[test]
    fn incomplete_table_never_claims_target_level_support() {
        let mut memory = fixture(None);
        let mut game = ctw_game::Game::new(&mut memory, 0x100000);
        let state = read(&mut game, Some("CraftTheWorld")).unwrap();
        assert_eq!(
            (state.start, state.next, state.target_supported),
            (100, 200, false)
        );
        assert!(target(&state, "max_level", None).is_err());
        assert!(target(&state, "set", Some(-1.0)).is_err());
    }

    #[test]
    fn live_xp_table_when_requested() {
        if std::env::var_os("CTW_LIVE_XP_TABLE").is_none() {
            return;
        }
        let state = super::super::xp_control_state().unwrap();
        assert!(state.level >= 1);
        assert!((state.start..state.next).contains(&state.xp));
        if ctw_memory::supports_steam_read(super::super::connection_status().read_only_build) {
            let index = state.level as usize;
            assert_eq!(state.thresholds.get(index - 1), Some(&state.start));
            assert_eq!(state.thresholds.get(index), Some(&state.next));
            assert!(state.thresholds.windows(2).all(|pair| pair[0] < pair[1]));
        }
        println!(
            "level={} xp={} start={} next={} entries={} complete={}",
            state.level,
            state.xp,
            state.start,
            state.next,
            state.thresholds.len(),
            state.target_supported
        );
    }

    #[test]
    fn xp_target_boundaries_and_python_rounding() {
        let mut memory = fixture(Some(0));
        let mut game = ctw_game::Game::new(&mut memory, 0x100000);
        let state = read(&mut game, Some("CraftTheWorld")).unwrap();
        assert_eq!(target(&state, "progress", Some(12.5)).unwrap(), 112);
        assert_eq!(target(&state, "progress", Some(13.5)).unwrap(), 114);
        assert_eq!(target(&state, "next_minus_one", None).unwrap(), 199);
        assert_eq!(target(&state, "add_levels", Some(-1.0)).unwrap(), 0);
        assert!(target(&state, "add_levels", Some(0.5)).is_err());
        assert!(target(&state, "level", Some(f64::NAN)).is_err());
    }
}
