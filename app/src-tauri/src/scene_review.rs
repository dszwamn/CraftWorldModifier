//! One explicit live observation at a time. The user can compare later
//! observations against the same baseline. No simulated operation is
//! forwarded to an in-game command or treated as evidence of a game event.
use crate::{
    runtime_checks::Layers,
    save_snapshots::{digest, unique_id},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
};
type Result<T> = std::result::Result<T, String>;
mod capture;
mod creatures;
mod plans;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Serialize, Deserialize, Debug, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum Scene {
    Quests,
    Pets,
    Doors,
    Collect,
    Pandora,
    Waves,
    Creatures,
    Entities,
}

#[derive(Default)]
struct Frame {
    pid: u32,
    world: String,
    signature: String,
    width: usize,
    height: usize,
    rows: BTreeMap<String, (String, Value)>,
    data: Value,
    layers: Option<Layers>,
}
impl Frame {
    fn row(&mut self, id: String, title: String, info: Value) -> Result<()> {
        if self.rows.insert(id, (title, info)).is_some() {
            return Err("本次观察含重复标识，无法逐项核对".into());
        }
        Ok(())
    }
    fn differences(&self, first: &Self) -> Result<Vec<Value>> {
        if self.pid != first.pid
            || self.world != first.world
            || self.signature != first.signature
            || self.width != first.width
            || self.height != first.height
        {
            return Err("世界、地图或进程已变化，请重新取样".into());
        }
        let mut rows = Vec::new();
        for id in self
            .rows
            .keys()
            .chain(first.rows.keys())
            .collect::<BTreeSet<_>>()
        {
            let a = first.rows.get(id);
            let b = self.rows.get(id);
            if a == b {
                continue;
            }
            let title = &b.or(a).unwrap().0;
            let status = if a.is_none() {
                "added"
            } else if b.is_none() {
                "missing"
            } else {
                "changed"
            };
            rows.push(json!({"id":id,"title":title,"status":status,"before":a.map(|v|&v.1),"after":b.map(|v|&v.1)}))
        }
        Ok(rows)
    }
}

struct Session {
    kind: Scene,
    token: String,
    baseline: Frame,
    latest: Option<Frame>,
    start_ms: u64,
}
static SESSION: Mutex<Option<Session>> = Mutex::new(None);

fn failure(error: String) -> Value {
    json!({"ok":false,"read_only":true,"applied":false,"error":error})
}
fn review(
    kind: Scene,
    token: Option<String>,
    get: impl FnOnce(Scene) -> Result<Frame>,
) -> Result<Value> {
    let mut guard = SESSION.lock().map_err(|_| "场景记录不可用")?;
    if let Some(old) = &token {
        if !guard
            .as_ref()
            .is_some_and(|s| s.kind == kind && s.token == *old)
        {
            return Err("场景记录已失效，请重新读取".into());
        }
    }
    let frame = get(kind)?;
    let now = crate::now_ms() as u64;
    let latest = unique_id();
    let mut response = json!({"ok":true,"kind":kind,"token":latest,"read_only":true,"applied":false,
        "signature":frame.signature,"pid":frame.pid,"width":frame.width,"height":frame.height,
        "data":frame.data,"observed":frame.rows.len(),"changes":[],"baseline_ms":now,"current_ms":now});
    if let Some(s) = guard.as_mut().filter(|_| token.is_some()) {
        let changes = match frame.differences(&s.baseline) {
            Ok(delta) => delta,
            Err(e) => {
                *guard = None;
                return Err(e);
            }
        };
        response["baseline_ms"] = json!(s.start_ms);
        response["changes"] = json!(changes);
        s.latest = Some(frame);
        s.token = latest;
    } else {
        *guard = Some(Session {
            kind,
            token: latest,
            baseline: frame,
            latest: None,
            start_ms: now,
        });
    }
    Ok(response)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn read_scene_review(kind: Scene, token: Option<String>) -> Value {
    review(kind, token, capture::read).unwrap_or_else(failure)
}

// Only the spell definition is transferred. Existing door timers naturally
// tick between samples and are deliberately excluded from this comparison.
fn matching_door_spell(old: &Frame, fresh: &Frame) -> Result<Value> {
    if old.pid != fresh.pid
        || old.world != fresh.world
        || old.signature != fresh.signature
        || old.width != fresh.width
        || old.height != fresh.height
        || !old.data["magic"].is_object()
        || old.data["magic"] != fresh.data["magic"]
    {
        return Err("普通门参数或世界已变化，请重新取样".into());
    }
    Ok(fresh.data["magic"].clone())
}

pub(super) fn door_spell(token: &str) -> Result<(u32, Value)> {
    let guard = SESSION.lock().map_err(|_| "观察记录不可用")?;
    let s = guard
        .as_ref()
        .filter(|s| s.kind == Scene::Doors && s.token == token)
        .ok_or("普通门记录已失效，请重新取样")?;
    let old = s.latest.as_ref().unwrap_or(&s.baseline);
    let fresh = capture::read(Scene::Doors)?;
    Ok((old.pid, matching_door_spell(old, &fresh)?))
}

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Request {
    Heal {
        index: Option<usize>,
        percent: f64,
    },
    Pets {
        species: String,
        count: u32,
        house: Option<usize>,
        limit: Option<u32>,
        automatic: bool,
    },
    Door {
        index: usize,
        operation: String,
        seconds: f64,
        elapsed: f64,
    },
    Duration {
        multiplier: f64,
    },
    Collect {
        point: Option<[usize; 2]>,
        drops: Vec<plans::Drop>,
    },
    Pandora {
        key: Option<String>,
        seconds: f64,
    },
    Wave {
        operation: String,
        seconds: f64,
    },
    Sites {
        points: Vec<Vec<i32>>,
        duration: f64,
        signature: String,
    },
    Cleanup {
        category: String,
        selection: Option<Vec<String>>,
    },
    Layout {
        batch: crate::object_layout::Batch,
    },
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn plan_scene_review(kind: Scene, token: String, request: Request) -> Value {
    if !matches!((&kind, &request), (Scene::Waves, Request::Sites { .. })) {
        return failure("该操作入口已移除，请使用对应的本局功能".into());
    }
    let run = || -> Result<Value> {
        let guard = SESSION.lock().map_err(|_| "观察记录不可用")?;
        let s = guard
            .as_ref()
            .filter(|s| s.kind == kind && s.token == token)
            .ok_or("场景已变化，请重新读取后核对")?;
        let f = s.latest.as_ref().unwrap_or(&s.baseline);
        let (pid, world) = capture::identity()?;
        if pid != f.pid || world != f.world {
            return Err("本局世界已变化，请重新取样".into());
        }
        let result = match (kind, request) {
            (
                Scene::Creatures,
                Request::Cleanup {
                    category,
                    selection,
                },
            ) => {
                let current = capture::read(kind)?;
                creatures::plan(f, &current, &category, selection.as_deref())?
            }
            (Scene::Entities, Request::Layout { batch }) => {
                let current = capture::read(kind)?;
                if !current.differences(f)?.is_empty() {
                    return Err("本局锚点列表已变化，请再读并对照".into());
                }
                plans::layout(&current, &batch)?
            }
            (k, q) => plans::build(k, f, q)?,
        };
        Ok(
            json!({"ok":true,"read_only":true,"applied":false,"kind":kind,"token":token,"pid":f.pid,"result":result}),
        )
    };
    run().unwrap_or_else(failure)
}
