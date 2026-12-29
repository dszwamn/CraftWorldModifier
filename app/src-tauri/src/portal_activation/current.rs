//! One target per activation. Old address-based IPC never enters this path.
use super::{
    parse_portal_address, read_u32, valid, validate_part_table, validate_portal_point, ACTIVE_FLAG,
    PARTS_BEGIN, PARTS_END, PART_SIZE, WORLD_X, WORLD_Y,
};
use crate::MapDimensions;
use ctw_memory::{LiveProcess, STEAM_27594712};
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
mod operation;
mod snapshot;
pub(crate) const LEVEL_PORTAL_CLASS: u32 = snapshot::CLASS;
#[cfg(test)]
mod tests;
pub(crate) use operation::{Action, Inputs, Step};
use snapshot::{Gate, Snapshot};
type Check<T> = Result<T, String>;
const CHANGED: &str = "当前世界已变化，请刷新后重新选门";
const BUSY: &str = "正在处理结构传送门，请等待当前操作结束";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct World {
    pid: u32,
    signature: String,
    world_session: String,
}
impl World {
    fn read(p: &mut LiveProcess) -> Check<(Self, MapDimensions)> {
        if p.read_only_build() != Some(STEAM_27594712) {
            return Err("本局选门激活仅适配 Steam 27594712".into());
        }
        let base = p.base;
        let d = crate::map_dimensions(p, base)?;
        Ok((
            Self {
                pid: p.pid,
                signature: crate::map_signature(d.0, d.2, d.3, d.4, d.5),
                world_session: crate::world_session::identity(p.pid, p.base, d),
            },
            d,
        ))
    }
    fn require(&self, p: &mut LiveProcess) -> Check<MapDimensions> {
        let (now, d) = Self::read(p)?;
        if self != &now {
            return Err(CHANGED.into());
        }
        Ok(d)
    }
    fn editing(&self) -> Check<()> {
        if crate::map_write_guard("请先开启地图编辑").is_some() {
            return Err("请先开启地图编辑".into());
        }
        crate::map_edit::structure::require_editor(self.pid, &self.signature, &self.world_session)
    }
    fn stamp(&self, mut v: Value) -> Value {
        v["pid"] = json!(self.pid);
        v["world_session"] = json!(self.world_session);
        v["signature"] = json!(self.signature);
        v
    }
}
struct Ticket {
    frame: Snapshot,
    serial: u32,
    token: String,
    confirmation: String,
    time: Instant,
}
static PLANS: Mutex<Option<Ticket>> = Mutex::new(None);
fn open() -> Check<LiveProcess> {
    LiveProcess::attach(crate::GAME_EXE).map_err(|e| e.to_string())
}
fn reply(r: Check<Value>) -> Value {
    r.unwrap_or_else(|error| json!({"ok":false,"error":error,"submitted":false}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn scan_structure_portals(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    let world = World {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    reply((|| {
        let mut ticket = PLANS.try_lock().map_err(|_| BUSY)?;
        *ticket = None;
        let mut p = open()?;
        let frame = Snapshot::read(&mut p, &world)?;
        let portals = frame
            .gates
            .iter()
            .map(|g| g.public(&world))
            .collect::<Check<Vec<_>>>()?;
        Ok(world.stamp(json!({"ok":true,"portals":portals})))
    })())
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_structure_activation(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
    serial: u32,
    token: String,
) -> Value {
    let world = World {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    reply((|| {
        let mut ticket = PLANS.try_lock().map_err(|_| BUSY)?;
        *ticket = None;
        world.editing()?;
        let mut p = open()?;
        let frame = Snapshot::read(&mut p, &world)?;
        let target = frame.select(serial, &token)?.public(&world)?;
        let confirmation = crate::save_snapshots::unique_id();
        let result = world.stamp(json!({"ok":true,"portal":target,"confirmation":confirmation}));
        *ticket = Some(Ticket {
            frame,
            serial,
            token,
            confirmation,
            time: Instant::now(),
        });
        Ok(result)
    })())
}

#[cfg(test)]
#[test]
#[ignore = "Use the current map to read LevelPortal parts and check the selected identity. No edit."]
fn inspect_current_gates() {
    let mut p = open().unwrap();
    let (world, _) = World::read(&mut p).unwrap();
    let frame = Snapshot::read(&mut p, &world).unwrap();
    let out = scan_structure_portals(
        world.pid,
        world.signature.clone(),
        world.world_session.clone(),
    );
    println!("gates {}", out["portals"]);
    assert_eq!(out["ok"], true);
    for g in &frame.gates {
        println!(
            "{} ids={:?} active={:?} parts={:?} note={:?}",
            g.key.id, g.key.ids, g.active, g.parts, g.problem
        );
        assert!(g.problem.is_none());
        if g.ready() {
            frame
                .select(g.key.serial, &g.token(&world).unwrap())
                .unwrap();
        }
    }
    assert_eq!(frame, Snapshot::read(&mut p, &world).unwrap());
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_structure_activation(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
    serial: u32,
    token: String,
    confirmation: String,
) -> Value {
    let world = World {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    reply((|| {
        let mut pending = PLANS.try_lock().map_err(|_| BUSY)?;
        let ticket = Ticket::consume(&mut pending, &world, serial, &token, &confirmation)?;
        let _action = super::PORTAL_LOCK.try_lock().map_err(|_| BUSY)?;
        let _entity = crate::special_entities::ENTITY_LOCK
            .try_lock()
            .map_err(|_| "本局有其他对象操作，请稍后重试")?;
        world.editing()?;
        let mut p = open()?;
        Ok(operation::perform(&mut operation::Live(&mut p), ticket))
    })())
}
