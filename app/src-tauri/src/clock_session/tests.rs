use super::*;
use ctw_game::{game_offsets as game, time_offsets as time};
use ctw_memory::MockMemory;

const BASE: u32 = 0x100000;
const CLOCK: u32 = 0x200000;
const SPEED: u32 = 0x300000;

fn fixture(active: f32) -> MockMemory {
    let mut mem = MockMemory::new();
    let mut c = vec![0; 256];
    c[..4].copy_from_slice(&(BASE + time::V1_DAYTIME_VTABLE_RVA).to_le_bytes());
    let t = time::DAY_COUNT as usize;
    c[t..t + 4].copy_from_slice(&11u32.to_le_bytes());
    for (i, n) in [310f32, 300., 330., 360., 560., 590., 620.]
        .iter()
        .enumerate()
    {
        let off = time::CURRENT as usize + i * 4;
        c[off..off + 4].copy_from_slice(&n.to_le_bytes());
    }
    let mut s = vec![0; 352];
    s[..4].copy_from_slice(&(BASE + game::V1_GAME_VTABLE_RVA).to_le_bytes());
    for (address, v) in [(game::SPEED_SOURCE, 2f32), (game::SPEED_ACTIVE, active)] {
        s[address as usize..address as usize + 4].copy_from_slice(&v.to_le_bytes());
    }
    mem.map(CLOCK, c).map(SPEED, s);
    mem
}

fn run(mem: &mut MockMemory, r: Request) -> Result<TimeReading> {
    let owner = World::new(123, "a".repeat(64))?;
    transact(
        &mut Game::new(mem, BASE),
        &owner,
        (Some(CLOCK), Some(SPEED)),
        r,
    )
}
fn bounds() -> TimeBounds {
    TimeBounds {
        day_end: 300.,
        sunset_mid: 330.,
        night_begin: 360.,
        night_end: 560.,
        sunrise_mid: 590.,
        cycle: 620.,
    }
}
fn jump(seconds: f32) -> Request {
    Request::Time {
        day: 11,
        bounds: bounds(),
        seconds,
    }
}
fn speed(v: f32, paused: bool) -> Request {
    Request::Speed {
        expected: 2.,
        paused,
        speed: v,
    }
}

#[test]
fn phases_and_custom_jump_touch_only_current_seconds() {
    for (n, phase) in [
        (0., "白天"),
        (150., "白天"),
        (330., "黄昏"),
        (460., "夜晚"),
        (590., "黎明"),
        (619.999, "黎明"),
    ] {
        let mut mem = fixture(2.);
        let mut expected = mem.snapshot();
        let t = run(&mut mem, jump(n)).unwrap();
        assert_eq!(
            (t.day_count, t.current, t.speed, t.active_speed),
            (Some(11), Some(n), Some(2.), Some(2.))
        );
        assert_eq!(t.phase.as_deref(), Some(phase));
        assert_eq!(t.world_session, Some("a".repeat(64)));
        let off = time::CURRENT as usize;
        expected[0].1[off..off + 4].copy_from_slice(&n.to_le_bytes());
        assert_eq!(mem.snapshot(), expected);
    }
}

#[test]
fn paused_and_live_speed_change_only_selected_rate() {
    for active in [0., 2.] {
        for v in [0.25, 0.5, 1., 2., 5., 20.] {
            let mut mem = fixture(active);
            let mut expected = mem.snapshot();
            let reply = run(&mut mem, speed(v, active == 0.)).unwrap();
            let off = game::SPEED_SOURCE as usize;
            expected[1].1[off..off + 4].copy_from_slice(&v.to_le_bytes());
            assert_eq!(mem.snapshot(), expected);
            assert_eq!(
                (reply.speed, reply.active_speed, reply.current),
                (Some(v), Some(active), Some(310.))
            );
        }
    }
}
#[test]
fn wrong_day_cycle_or_pause_and_invalid_targets_do_not_write() {
    let mut mem = fixture(2.);
    let before = mem.snapshot();
    let mut changed = bounds();
    changed.sunset_mid = 325.;
    for req in [
        Request::Time {
            day: 10,
            bounds: bounds(),
            seconds: 20.,
        },
        Request::Time {
            day: 11,
            bounds: changed,
            seconds: 20.,
        },
        Request::Speed {
            expected: 1.,
            paused: false,
            speed: 2.5,
        },
        jump(-0.1),
        jump(620.),
        jump(621.),
        jump(f32::NAN),
        speed(3., true),
        speed(0., false),
        speed(0.249, false),
        speed(20.1, false),
        speed(f32::INFINITY, false),
    ] {
        assert!(run(&mut mem, req).is_err());
        assert_eq!(before, mem.snapshot());
    }
}
#[test]
fn stale_handles_and_bad_world_do_not_accept_a_target() {
    for (address, req) in [(CLOCK, jump(21.)), (SPEED, speed(3., false))] {
        let mut mem = fixture(2.);
        mem.write(address, &[0; 4]).unwrap();
        let before = mem.snapshot();
        assert!(run(&mut mem, req).is_err());
        assert_eq!(before, mem.snapshot());
    }
    assert!(apply(0, "".into(), jump(0.)).is_err());
    assert!(apply(123, "bad".into(), speed(3., false)).is_err());
}

#[test]
#[ignore = "现场闭环：临时调整当前时间和速度后恢复原值"]
fn live_current_build_time_and_speed_round_trip() {
    let mut process = ctw_memory::LiveProcess::attach(crate::GAME_EXE).expect("game");
    let pid = process.pid;
    let token = crate::world_session::source(&mut process).expect("world");
    println!("timer locks={}", crate::get_timer_locks());
    let before = crate::read_time_from(&mut process);
    let day = before.day_count.expect("day");
    let bounds = before.bounds.expect("bounds");
    let current = before.current.expect("current");
    let target = (current + 10.0).min(bounds.cycle - 0.5);
    let changed = apply(
        pid,
        token.clone(),
        Request::Time {
            day,
            bounds,
            seconds: target,
        },
    );
    println!(
        "time before={current} target={target} ok={} error={:?}",
        changed.is_ok(),
        changed.as_ref().err()
    );
    assert!(
        changed.is_ok(),
        "time write failed: {:?}",
        changed.as_ref().err()
    );
    let restored = apply(
        pid,
        token.clone(),
        Request::Time {
            day,
            bounds,
            seconds: current,
        },
    );
    println!(
        "time restore ok={} error={:?}",
        restored.is_ok(),
        restored.as_ref().err()
    );
    assert!(
        restored.is_ok(),
        "time restore failed: {:?}",
        restored.as_ref().err()
    );

    let active = before.active_speed.expect("active speed");
    let selected = before.speed.expect("selected speed");
    let speed_target = if selected < 2.0 { 2.0 } else { 1.0 };
    let speed_changed = apply(
        pid,
        token.clone(),
        Request::Speed {
            expected: selected,
            paused: active == 0.0,
            speed: speed_target,
        },
    );
    println!(
        "speed before={selected} target={speed_target} ok={} error={:?}",
        speed_changed.is_ok(),
        speed_changed.as_ref().err()
    );
    assert!(
        speed_changed.is_ok(),
        "speed write failed: {:?}",
        speed_changed.as_ref().err()
    );
    let speed_restored = apply(
        pid,
        token,
        Request::Speed {
            expected: speed_target,
            paused: active == 0.0,
            speed: selected,
        },
    );
    println!(
        "speed restore ok={} error={:?}",
        speed_restored.is_ok(),
        speed_restored.as_ref().err()
    );
    assert!(
        speed_restored.is_ok(),
        "speed restore failed: {:?}",
        speed_restored.as_ref().err()
    );
}
