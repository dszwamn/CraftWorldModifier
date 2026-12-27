//! A short, user-initiated comparison. No live timer is changed. The
//! preview is computed from each reading and discarded on a stop event.
use crate::{map_dimensions, map_source_unchanged, read_pandora_status, GAME_EXE};
use ctw_memory::{supports_steam_read, LiveProcess};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;
static READING: Mutex<()> = Mutex::new(());
const COUNT: usize = 3;
use super::track::{remaining, MAX};

#[derive(Clone, Debug)]
struct Reading {
    spawner: String,
    seconds: f64,
    chests: u32,
    elapsed_ms: u64,
}

fn parse(raw: Value, pid: u32, elapsed_ms: u64) -> Result<Reading> {
    if raw["ok"] != true {
        return Err(raw["error"]
            .as_str()
            .or_else(|| raw["state"].as_str())
            .unwrap_or("潘多拉状态不完整")
            .to_owned());
    }
    let bad = "生成器、盒子或计时读数无效，请刷新";
    let seconds = raw["countdown_seconds"]
        .as_f64()
        .filter(|s| (-1.0..=MAX).contains(s))
        .ok_or(bad)?;
    let chests = raw["chest_count"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or(bad)?;
    let spawner = raw["spawner"]
        .as_str()
        .filter(|k| !k.is_empty())
        .ok_or(bad)?
        .to_owned();
    if !super::measurement(&raw) || raw["pid"] != pid || raw["chest_exists"] != (chests > 0) {
        return Err(bad.into());
    }
    Ok(Reading {
        spawner,
        seconds,
        chests,
        elapsed_ms,
    })
}

#[derive(Debug, Serialize, PartialEq, Eq, Copy, Clone)]
#[serde(rename_all = "snake_case")]
enum Event {
    First,
    Unchanged,
    Decreased,
    Restart,
    Chest,
    Unknown,
    Expired,
}
#[derive(Debug, Serialize)]
struct Row {
    elapsed_ms: u64,
    seconds: f64,
    chests: u32,
    event: Event,
    projected: Option<f64>,
    preview: Option<f64>,
}

fn classify(prev: Option<&Reading>, sample: &Reading) -> Event {
    if sample.chests != 0 {
        return Event::Chest;
    }
    if sample.seconds < 0. {
        return Event::Unknown;
    }
    if sample.seconds == 0. {
        return Event::Expired;
    }
    match prev {
        None => Event::First,
        Some(v) if sample.seconds > v.seconds => Event::Restart,
        Some(v) if sample.seconds < v.seconds => Event::Decreased,
        Some(_) => Event::Unchanged,
    }
}

fn compare(target: Option<f64>, mut read: impl FnMut() -> Result<Reading>) -> Result<Vec<Row>> {
    if target.is_some_and(|n| !(0.1..=MAX).contains(&n)) {
        return Err("演练目标需在 0.1 至 604800 秒之间".into());
    }
    let mut previous: Option<Reading> = None;
    let mut rows = Vec::new();
    for _ in 0..COUNT {
        let sample = read()?;
        if !(-1.0..=MAX).contains(&sample.seconds)
            || previous
                .as_ref()
                .is_some_and(|p| p.spawner != sample.spawner || p.elapsed_ms >= sample.elapsed_ms)
        {
            return Err("生成器或采样顺序变化，本次对照已丢弃".into());
        }
        let event = classify(previous.as_ref(), &sample);
        let stop = matches!(
            event,
            Event::Chest | Event::Unknown | Event::Expired | Event::Restart
        );
        // Advance the detached timer only by the observed game-time delta.
        // Never infer elapsed game time from wall clock or speculate beyond
        // the first interval that would have reached zero.
        let projected = if stop {
            None
        } else {
            target.map(|seconds| {
                previous.as_ref().map_or(sample.seconds, |p| {
                    remaining(seconds, p.seconds, sample.seconds)
                })
            })
        };
        let stop = stop || projected == Some(0.);
        let preview = if stop { None } else { target };
        rows.push(Row {
            elapsed_ms: sample.elapsed_ms,
            seconds: sample.seconds,
            chests: sample.chests,
            event,
            projected,
            preview,
        });
        if stop {
            break;
        }
        previous = Some(sample);
    }
    Ok(rows)
}

fn run(pid: u32, build: u32, target: Option<f64>) -> Result<Value> {
    let _guard = READING.try_lock().map_err(|_| "正在读取，稍后重试")?;
    if !supports_steam_read(Some(build)) || pid == 0 {
        return Err("请先连接支持复查的 Steam 存档世界".into());
    }
    let mut process = LiveProcess::attach(GAME_EXE).map_err(|_| "未连接游戏")?;
    if process.pid != pid || process.read_only_build() != Some(build) {
        return Err("游戏进程或版本发生变化，请刷新".into());
    }
    let base = process.base;
    let dims = map_dimensions(&mut process, base)?;
    let mut start = None;
    let rows = compare(target, || {
        if start.is_some() {
            std::thread::sleep(Duration::from_millis(crate::LOCK_INTERVAL_MS));
        }
        let bad = "本局地图已变化，已丢弃本次采样";
        if !map_source_unchanged(&mut process, base, dims) {
            return Err(bad.into());
        }
        let raw = read_pandora_status(&mut process);
        if !map_source_unchanged(&mut process, base, dims) {
            return Err(bad.into());
        }
        let now = Instant::now();
        let elapsed_ms = now.duration_since(*start.get_or_insert(now)).as_millis() as u64;
        parse(raw, pid, elapsed_ms)
    })?;
    Ok(
        json!({"ok":true,"pid":pid,"build":build,"read_only":true,"executed":false,
        "lock_active":false,"target":target,"rows":rows}),
    )
}

#[tauri::command(async)]
pub(crate) fn review_pandora_timer(pid: u32, build: u32, target: Option<f64>) -> Value {
    run(pid, build, target)
        .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"executed":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn probe(samples: &[(f64, u32)], target: Option<f64>) -> Result<Vec<Row>> {
        let mut values = samples.iter().enumerate();
        compare(target, || {
            let (i, &(seconds, chests)) = values.next().expect("should have stopped");
            Ok(Reading {
                elapsed_ms: i as u64 * 400,
                spawner: "x".into(),
                seconds,
                chests,
            })
        })
    }
    #[test]
    fn idle_running_or_paused_keeps_the_source_distinct() {
        let samples = [(60., 0), (59.95, 0), (59.95, 0)];
        for target in [None, Some(0.1), Some(MAX)] {
            let rows = probe(&samples, target).unwrap();
            assert_eq!(rows.len(), 3);
            for (i, event) in [Event::First, Event::Decreased, Event::Unchanged]
                .into_iter()
                .enumerate()
            {
                assert_eq!(rows[i].event, event);
                assert_eq!(rows[i].preview, target);
                assert_eq!(rows[i].seconds, samples[i].0);
            }
        }
        for t in [0., -1., 0.099, MAX + 0.1, f64::INFINITY, f64::NAN] {
            assert!(probe(&[], Some(t)).is_err());
        }
    }
    #[test]
    fn a_short_target_cannot_skip_past_zero() {
        let samples = [(60., 0), (59.5, 0)];
        for seconds in [0.1, 0.5] {
            let rows = probe(&samples, Some(seconds)).unwrap();
            assert_eq!(rows[0].projected, Some(60.));
            assert_eq!(rows[1].projected, Some(0.));
            assert!(rows[1].preview.is_none());
            assert_eq!(rows[1].seconds, 59.5);
        }
        let rows = probe(&[(10., 0), (9.5, 0), (9.4, 0)], Some(2.)).unwrap();
        assert_eq!(rows[1].projected, Some(1.5));
        assert!((rows[2].projected.unwrap() - 1.9).abs() < 1e-9);
        assert_eq!(rows[2].preview, Some(2.));
    }

    #[test]
    fn first_invalid_event_ends_the_preview_before_the_next_tick() {
        for (seconds, chests, event) in [
            (-1., 0, Event::Unknown),
            (0., 0, Event::Expired),
            (0., 1, Event::Chest),
            (9., 2, Event::Chest),
            (10.5, 0, Event::Restart),
        ] {
            let rows = probe(&[(10., 0), (seconds, chests)], Some(5.)).unwrap();
            assert_eq!(rows.len(), 2);
            assert_eq!(rows[0].preview, Some(5.));
            assert_eq!(rows[1].event, event);
            assert!(rows[1].preview.is_none());
            if event != Event::Restart {
                assert_eq!(probe(&[(seconds, chests)], None).unwrap().len(), 1);
            }
        }
    }
    #[test]
    fn mismatched_scene_pid_or_spawner_drops_partial_results() {
        let raw = json!({"ok":true,"pid":4,"read_only":true,"chest_count":1,"chest_exists":true,
                        "spawner":"a","countdown_seconds":0.0});
        assert!(parse(raw.clone(), 5, 0).is_err());
        for (k, v) in [
            ("read_only", json!(false)),
            ("chest_exists", json!(false)),
            ("chest_count", json!(-1)),
            ("countdown_seconds", json!(MAX + 1.)),
            ("spawner", json!("")),
        ] {
            let mut bad = raw.clone();
            bad[k] = v;
            assert!(parse(bad, 4, 0).is_err());
        }
        let mut first = parse(raw, 4, 0).unwrap();
        first.chests = 0;
        first.seconds = 30.;
        for second in [
            Err("地图切换".into()),
            Ok(Reading {
                elapsed_ms: 1,
                spawner: "b".into(),
                ..first.clone()
            }),
            Ok(first.clone()),
        ] {
            let mut readings = [Ok(first.clone()), second].into_iter();
            assert!(compare(Some(10.), || readings.next().unwrap()).is_err());
        }
    }
    #[test]
    fn current_world_when_requested() {
        if std::env::var_os("CTW_PANDORA_LIVE_READ").is_none() {
            return;
        }
        let status = crate::connection_status();
        let v = run(
            status.pid.unwrap(),
            status.read_only_build.unwrap(),
            Some(120.),
        )
        .unwrap();
        assert_eq!(v["executed"], false);
        assert_eq!(v["lock_active"], false);
        assert!((1..=COUNT).contains(&v["rows"].as_array().unwrap().len()));
        eprintln!("PANDORA_REVIEW {v}");
    }
}
