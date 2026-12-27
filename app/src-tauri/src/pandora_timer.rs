use ctw_memory::MemorySource;
pub(crate) mod disk;
pub(crate) mod hold;
pub(crate) mod review;
pub(crate) mod runtime;
pub(crate) mod track;

pub(crate) const TIMER_OFFSET: u32 = 0x118;
const CHEST_TALK: &[u8] = b"pandora_chest_talk_";

// A status sample is observational even when the connected build can edit.
fn measurement(raw: &serde_json::Value) -> bool {
    (raw["read_only"] == true && raw["executed"] != true)
        || (raw["read_only"] == false
            && raw["executed"] == false
            && raw["build"]
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .is_some_and(|b| ctw_memory::supports_steam_write(Some(b))))
}

fn read_u32<M: MemorySource>(memory: &M, address: u32) -> Option<u32> {
    let bytes: [u8; 4] = memory.read(address, 4).ok()?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

pub(crate) fn inspect<M: MemorySource>(memory: &M, address: u32, vtable: u32) -> Option<f32> {
    if !ctw_game::valid_runtime_pointer(address as i32)
        || address & 3 != 0
        || read_u32(memory, address)? != vtable
    {
        return None;
    }
    let timer = f32::from_bits(read_u32(memory, address.checked_add(TIMER_OFFSET)?)?);
    (timer.is_finite() && (-1.0..=604800.0).contains(&timer)).then_some(timer)
}

pub(crate) fn candidates<M: MemorySource>(
    memory: &M,
    hits: &[u32],
    vtable: u32,
) -> Vec<(u32, f32)> {
    let mut result = Vec::new();
    for &address in hits {
        if result.iter().any(|(other, _)| *other == address) {
            continue;
        }
        if let Some(timer) = inspect(memory, address, vtable) {
            result.push((address, timer));
        }
    }
    result
}

pub(crate) fn valid_chest<M: MemorySource>(memory: &M, address: u32, vtable: u32) -> bool {
    if !ctw_game::valid_runtime_pointer(address as i32)
        || address & 3 != 0
        || read_u32(memory, address) != Some(vtable)
    {
        return false;
    }
    let Some(talk) = address
        .checked_add(0x148)
        .and_then(|value| read_u32(memory, value))
    else {
        return false;
    };
    let Some(length) = address
        .checked_add(0x158)
        .and_then(|value| read_u32(memory, value))
    else {
        return false;
    };
    let Some(capacity) = address
        .checked_add(0x15c)
        .and_then(|value| read_u32(memory, value))
    else {
        return false;
    };
    length as usize == CHEST_TALK.len()
        && (length..=4096).contains(&capacity)
        && ctw_game::valid_runtime_pointer(talk as i32)
        && memory
            .read(talk, length as usize)
            .is_ok_and(|bytes| bytes == CHEST_TALK)
}

pub(crate) fn chests<M: MemorySource>(memory: &M, hits: &[u32], vtable: u32) -> Vec<u32> {
    let mut found = Vec::new();
    for &address in hits {
        if !found.contains(&address) && valid_chest(memory, address, vtable) {
            found.push(address);
        }
    }
    found
}

/// Looks for catalog event identifiers in a validated chest payload.  The
/// game keeps the selected event as an owned string in the chest graph on
/// some builds.  A match is reported as evidence only, since unrelated
/// serialized fields can also retain an event identifier.
pub(crate) fn event_key_candidates<M: MemorySource>(
    memory: &M,
    address: u32,
    keys: &[String],
) -> Vec<String> {
    let Ok(payload) = memory.read(address, 0x1000) else {
        return Vec::new();
    };
    keys.iter()
        .filter(|key| {
            !key.is_empty()
                && payload
                    .windows(key.len())
                    .any(|window| window == key.as_bytes())
        })
        .cloned()
        .collect()
}

#[derive(Debug, PartialEq)]
pub(crate) struct WriteFailure {
    pub message: String,
    pub unconfirmed: bool,
}

/// The caller must pause the target process before calling this function.
pub(crate) fn write_paused<M: MemorySource>(
    memory: &mut M,
    address: u32,
    vtable: u32,
    target: f32,
) -> Result<(f32, f32), WriteFailure> {
    let fail = |message: &str, unconfirmed| WriteFailure {
        message: message.into(),
        unconfirmed,
    };
    if !target.is_finite() || !(0.1..=604800.0).contains(&target) {
        return Err(fail("倒计时需在 0.1 至 604800 秒之间", false));
    }
    let before = inspect(memory, address, vtable)
        .ok_or_else(|| fail("暂停后生成器校验失败，未写入", false))?;
    let timer_address = address
        .checked_add(TIMER_OFFSET)
        .ok_or_else(|| fail("生成器地址无效，未写入", false))?;
    let write = memory.write(timer_address, &target.to_le_bytes());
    let identity_ok = read_u32(memory, address) == Some(vtable);
    let actual = read_u32(memory, timer_address);
    if write.is_ok() && identity_ok && actual == Some(target.to_bits()) {
        return Ok((before, target));
    }
    if identity_ok && actual == Some(before.to_bits()) {
        return Err(fail("写入未确认，原始倒计时仍在", false));
    }
    if identity_ok && actual == Some(target.to_bits()) {
        let rolled_back = memory.write(timer_address, &before.to_le_bytes()).is_ok()
            && read_u32(memory, address) == Some(vtable)
            && read_u32(memory, timer_address) == Some(before.to_bits());
        if rolled_back {
            return Err(fail("写入报告失败，已回读确认恢复原始倒计时", false));
        }
    }
    Err(fail(
        "写入或回滚结果未确认，请检查游戏状态，勿直接重复提交",
        true,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemError, MockMemory};

    const ADDRESS: u32 = 0x20000;
    const VTABLE: u32 = 0x400000;

    fn memory() -> MockMemory {
        let mut bytes = vec![0u8; 0x120];
        bytes[..4].copy_from_slice(&VTABLE.to_le_bytes());
        bytes[0x118..0x11c].copy_from_slice(&123.0f32.to_le_bytes());
        let mut memory = MockMemory::new();
        memory.map(ADDRESS, bytes);
        memory
    }

    #[test]
    fn validates_unique_aligned_live_candidates() {
        let memory = memory();
        assert_eq!(
            candidates(&memory, &[ADDRESS + 1, ADDRESS, ADDRESS], VTABLE),
            [(ADDRESS, 123.0)]
        );
        assert_eq!(inspect(&memory, ADDRESS, VTABLE + 4), None);
    }

    #[test]
    fn paused_write_rechecks_vtable_and_round_trips() {
        let mut memory = memory();
        assert_eq!(
            write_paused(&mut memory, ADDRESS, VTABLE + 4, 60.0)
                .unwrap_err()
                .unconfirmed,
            false
        );
        assert_eq!(inspect(&memory, ADDRESS, VTABLE), Some(123.0));
        assert_eq!(
            write_paused(&mut memory, ADDRESS, VTABLE, 60.0).unwrap(),
            (123.0, 60.0)
        );
        assert_eq!(inspect(&memory, ADDRESS, VTABLE), Some(60.0));
    }

    #[test]
    fn chest_requires_vtable_and_owned_string_signature() {
        let mut bytes = vec![0u8; 0x160];
        bytes[..4].copy_from_slice(&VTABLE.to_le_bytes());
        bytes[0x148..0x14c].copy_from_slice(&0x30000u32.to_le_bytes());
        bytes[0x158..0x15c].copy_from_slice(&(CHEST_TALK.len() as u32).to_le_bytes());
        bytes[0x15c..0x160].copy_from_slice(&32u32.to_le_bytes());
        let mut memory = MockMemory::new();
        memory.map(ADDRESS, bytes).map(0x30000, CHEST_TALK.to_vec());
        assert!(valid_chest(&memory, ADDRESS, VTABLE));
        assert_eq!(chests(&memory, &[ADDRESS, ADDRESS], VTABLE), [ADDRESS]);
        assert!(!valid_chest(&memory, ADDRESS + 1, VTABLE));
        assert!(!valid_chest(&memory, ADDRESS, VTABLE + 4));
        memory.write(0x30000, b"x").unwrap();
        assert!(!valid_chest(&memory, ADDRESS, VTABLE));
    }

    #[test]
    fn event_key_candidates_only_reports_payload_matches() {
        let mut memory = MockMemory::new();
        let mut payload = vec![0u8; 0x1000];
        payload[..17].copy_from_slice(b"alpha_event other");
        memory.map(ADDRESS, payload);
        assert_eq!(
            event_key_candidates(
                &memory,
                ADDRESS,
                &["alpha_event".into(), "missing_event".into()]
            ),
            vec!["alpha_event"]
        );
    }

    struct Faulty {
        inner: MockMemory,
        writes: usize,
        rollback_fails: bool,
    }
    impl MemorySource for Faulty {
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.inner.read(addr, len)
        }
        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            self.writes += 1;
            if self.writes == 1 {
                self.inner.write(addr, bytes)?;
                return Err(MemError::Io("reported failure after write".into()));
            }
            if self.rollback_fails {
                return Err(MemError::Io("rollback failed".into()));
            }
            self.inner.write(addr, bytes)
        }
    }

    #[test]
    fn distinguishes_confirmed_rollback_from_uncertain_write() {
        for rollback_fails in [false, true] {
            let mut memory = Faulty {
                inner: memory(),
                writes: 0,
                rollback_fails,
            };
            let error = write_paused(&mut memory, ADDRESS, VTABLE, 60.0).unwrap_err();
            assert_eq!(error.unconfirmed, rollback_fails);
            assert_eq!(
                inspect(&memory, ADDRESS, VTABLE),
                Some(if rollback_fails { 60.0 } else { 123.0 })
            );
        }
    }

    #[test]
    fn live_status_when_explicitly_requested() {
        if std::env::var_os("CTW_PANDORA_LIVE_READ").is_none() {
            return;
        }
        let status = super::super::get_pandora_status();
        assert_eq!(status["ok"], true, "{status}");
        let connection = super::super::connection_status();
        assert_eq!(
            status["read_only"],
            !ctw_memory::supports_steam_write(connection.read_only_build)
        );
        assert_eq!(status["pid"].as_u64(), connection.pid.map(u64::from));
        let seconds = status["countdown_seconds"].as_f64().unwrap();
        let count = status["chest_count"].as_u64().unwrap();
        assert!(seconds.is_finite() && seconds >= -1.0);
        assert_eq!(status["chest_exists"], count > 0);
        println!("PANDORA_READ_ONLY seconds={seconds} chests={count} status={status}");
    }

    #[test]
    fn live_force_event_when_explicitly_requested() {
        if std::env::var_os("CTW_PANDORA_LIVE_FORCE").is_none() {
            return;
        }
        let status = super::super::get_pandora_status();
        assert_eq!(status["ok"], true, "{status}");
        assert_eq!(status["chest_count"], 0, "提交前仍有潘多拉盒：{status}");
        let override_status = super::super::get_pandora_override_status();
        if override_status["state"] == "legacy" {
            let restored = super::super::restore_pandora_events();
            println!("PANDORA_LEGACY_RESTORED={restored}");
            assert_eq!(restored["ok"], true, "{restored}");
        }
        let pid = status["pid"].as_u64().map(|value| value as u32);
        let world = status["world_session"].as_str().map(str::to_owned);
        let round = status["generator_serial"].as_u64().map(|generator| runtime::Countdown {
            generator: generator as u32,
            seconds: status["countdown_seconds"].as_f64().unwrap() as f32,
        });
        let result = super::super::force_pandora_event("treasure_found".to_string(), pid, world, round);
        println!("PANDORA_LIVE_FORCED={result}");
        assert_eq!(result["ok"], true, "{result}");
        assert_eq!(result["restart_required"], false);
    }

    #[test]
    fn live_event_generates_without_restart_when_explicitly_requested() {
        if std::env::var_os("CTW_PANDORA_LIVE_GENERATE").is_none() {
            return;
        }
        let before = super::super::get_pandora_status();
        assert_eq!(before["ok"], true, "{before}");
        assert_eq!(before["chest_count"], 0, "生成前已有潘多拉盒：{before}");
        let pid = before["pid"].as_u64().map(|value| value as u32);
        let world = before["world_session"].as_str().map(str::to_owned);
        let timer = super::super::set_pandora_spawn_timer(5.0, pid, world);
        println!("PANDORA_TIMER_SHORTENED={timer}");
        assert_eq!(timer["ok"], true, "{timer}");
        std::thread::sleep(std::time::Duration::from_secs(8));
        let after = super::super::get_pandora_status();
        println!("PANDORA_LIVE_GENERATED={after}");
        assert_eq!(after["ok"], true, "{after}");
        assert!(after["chest_count"].as_u64().unwrap_or(0) >= 1, "{after}");
        let restored = super::super::restore_pandora_events();
        println!("PANDORA_FILE_RESTORED={restored}");
        assert_eq!(restored["ok"], true, "{restored}");
    }
}
