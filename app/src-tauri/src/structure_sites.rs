//! Current-world structure selection. No IPC payload contains writable grid
//! coordinates, object addresses, or client-provided layer masks.
use crate::{map_edit::structure::Target, world_objects, MapDimensions};
use ctw_memory::{LiveProcess, STEAM_27594712};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::{Duration, Instant};

mod execute;
pub(crate) mod generation;
mod models;
mod plan;
#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, String>;
type Tile = (u16, u16);
const EMPTY: u16 = u16::MAX;
const CHANGED: &str = "本局、结构图层或对象已变化，请重新扫描";
const TOO_MANY: usize = 4096;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Owner {
    pid: u32,
    signature: String,
    world_session: String,
}
impl Owner {
    fn current(p: &mut LiveProcess) -> Result<(Self, MapDimensions)> {
        if p.read_only_build() != Some(STEAM_27594712) {
            return Err("当前游戏版本尚未适配逐层结构清理".into());
        }
        let base = p.base;
        let d = crate::map_dimensions(p, base)?;
        let owner = Self {
            pid: p.pid,
            signature: crate::map_signature(d.0, d.2, d.3, d.4, d.5),
            world_session: crate::world_session::identity(p.pid, base, d),
        };
        Ok((owner, d))
    }
    fn require(&self, p: &mut LiveProcess) -> Result<MapDimensions> {
        let (now, d) = Self::current(p)?;
        if self != &now {
            return Err(CHANGED.into());
        }
        Ok(d)
    }
    fn stamp(&self, mut v: Value) -> Value {
        v["pid"] = json!(self.pid);
        v["signature"] = json!(self.signature);
        v["world_session"] = json!(self.world_session);
        v
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    col: usize,
    row: usize,
    width: usize,
    height: usize,
}
impl Bounds {
    fn shape(self) -> (usize, usize) {
        (self.width, self.height)
    }
    fn contains(self, x: usize, y: usize) -> bool {
        x >= self.col && x < self.col + self.width && y >= self.row && y < self.row + self.height
    }
    fn intersects(self, b: Self) -> bool {
        self.col < b.col + b.width
            && b.col < self.col + self.width
            && self.row < b.row + b.height
            && b.row < self.row + self.height
    }
    fn index(self, x: usize, y: usize) -> usize {
        (y - self.row) * self.width + x - self.col
    }
    fn point(self, k: usize) -> (usize, usize) {
        (self.col + k % self.width, self.row + k / self.width)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Registration {
    index: u32,
    kind: u32,
    bounds: Bounds,
    anchor: [u32; 4],
}
fn registrations(p: &mut LiveProcess, d: MapDimensions) -> Result<Vec<Registration>> {
    let base = p.base;
    let rooms = ctw_game::Game::new(p, base).scan_rooms(d.2, d.3)?;
    let mut total = 0;
    rooms
        .iter()
        .map(|r| {
            let (x, y, w, h) = ctw_structure::span_bounds(
                r.anchor_col.into(),
                r.anchor_row.into(),
                r.span_width.into(),
                r.span_height.into(),
                d.2.into(),
                d.3.into(),
            )
            .ok_or("房间登记越界，请刷新地图")?;
            let bounds = Bounds {
                col: x as usize,
                row: y as usize,
                width: w as usize,
                height: h as usize,
            };
            total += w * h;
            if w < 1 || h < 1 || total > 2_000_000 {
                return Err("登记区域超出可核对范围".into());
            }
            Ok(Registration {
                index: r.record_index,
                kind: r.native_type,
                bounds,
                anchor: [r.anchor_col, r.anchor_row, r.span_width, r.span_height].map(f32::to_bits),
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct Object {
    col: usize,
    row: usize,
    id: String,
    serial: u32,
    addr: u32,
    class: String,
    registered: bool,
    position: [u64; 4],
}
impl Object {
    fn at(&self, b: Bounds, m: &ctw_structure::template_objects::Marker) -> bool {
        self.col == b.col + m.col && self.row == b.row + m.row && self.id == m.id
    }
    fn from_value(v: &Value, w: usize, h: usize) -> Option<Self> {
        let col = usize::try_from(v["col"].as_u64()?).ok()?;
        let row = usize::try_from(v["row"].as_u64()?).ok()?;
        let addr = u32::from_str_radix(v["address"].as_str()?.strip_prefix("0x")?, 16).ok()?;
        if col >= w || row >= h || addr == 0 {
            return None;
        }
        let pos = |k: &str| v[k].as_f64().filter(|f| f.is_finite()).map(f64::to_bits);
        Some(Self {
            col,
            row,
            addr,
            id: v["id"].as_str()?.to_ascii_lowercase(),
            serial: u32::try_from(v["serial"].as_u64()?).ok()?,
            class: v["vtable"].as_str()?.to_owned(),
            registered: v["registered"].as_bool()?,
            position: [
                pos("world_x")?,
                pos("world_y")?,
                pos("world_width")?,
                pos("world_height")?,
            ],
        })
    }
    // Estimate only for exclusion. A large player object may be anchored
    // just outside a structure, but still cover several of its layer words.
    // No cell in this footprint is ever a new removal target.
    fn protection(&self, unit: usize) -> Bounds {
        let unit = unit.max(1) as f64;
        let extent = |axis: usize, anchor: usize| {
            let center = f64::from_bits(self.position[axis]) / unit;
            let size = f64::from_bits(self.position[axis + 2]).abs() / unit;
            if size <= 1.0 || !size.is_finite() || !center.is_finite() {
                return (anchor, 1);
            }
            let center = if center.floor() == anchor as f64 {
                center
            } else {
                anchor as f64 + 0.5
            };
            let left = ((center - size / 2.0).floor().max(0.0) as usize).min(anchor);
            let end = ((center + size / 2.0).ceil().min(1000.0) as usize).max(anchor + 1);
            (left, end - left)
        };
        let (col, width) = extent(0, self.col);
        let (row, height) = extent(1, self.row);
        Bounds {
            col,
            row,
            width,
            height,
        }
    }
    fn public(&self) -> Value {
        json!({"col":self.col,"row":self.row,"id":self.id,"name":world_objects::display_name(&self.id),"serial":self.serial})
    }
}
/// The only targets accepted by the fixture removal path are produced by
/// plan::project after matching a specific template against a fresh frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Member(Object);
impl Member {
    pub(crate) fn address(&self) -> u32 {
        self.0.addr
    }
}

#[derive(Clone)]
struct Frame {
    owner: Owner,
    unit: usize,
    width: usize,
    tiles: Vec<Tile>,
    registrations: Vec<Registration>,
    objects: Vec<Object>,
}
impl Frame {
    fn at(&self, x: usize, y: usize) -> Option<Tile> {
        if x >= self.width {
            return None;
        }
        self.tiles
            .get(y.checked_mul(self.width)?.checked_add(x)?)
            .copied()
    }
    fn region(&self, b: Bounds) -> Result<Vec<Tile>> {
        (0..b.width * b.height)
            .map(|k| {
                let (x, y) = b.point(k);
                self.at(x, y).ok_or_else(|| CHANGED.to_string())
            })
            .collect()
    }
    fn items(&self, b: Bounds) -> Vec<Object> {
        self.objects
            .iter()
            .filter(|o| b.contains(o.col, o.row))
            .cloned()
            .collect()
    }
    fn near(&self, b: Bounds) -> Vec<Object> {
        self.objects
            .iter()
            .filter(|o| o.protection(self.unit).intersects(b))
            .cloned()
            .collect()
    }
    fn read(p: &mut LiveProcess, owner: &Owner) -> Result<Self> {
        let d = owner.require(p)?;
        let regs = registrations(p, d)?;
        let base = p.base;
        let raw = crate::runtime_checks::read_layers(p, base, d)?;
        let tiles: Vec<_> = raw
            .front
            .iter()
            .zip(&raw.w2)
            .map(|(&a, &b)| (a as u16, b as u16))
            .collect();
        if tiles.len() != (d.2 * d.3) as usize {
            return Err("地图图层不完整".into());
        }
        let objects = read_objects(p, d, owner)?;
        if registrations(p, d)? != regs || owner.require(p)? != d {
            return Err(CHANGED.into());
        }
        Ok(Self {
            owner: owner.clone(),
            width: d.2 as usize,
            unit: (d.4 / d.2 as f32) as usize,
            tiles,
            objects,
            registrations: regs,
        })
    }
}
fn read_objects(p: &mut LiveProcess, d: MapDimensions, owner: &Owner) -> Result<Vec<Object>> {
    let scan = world_objects::scan_from(p, d, Some(false), true)?;
    if scan["world_session"] != owner.world_session {
        return Err(CHANGED.into());
    }
    let entries = world_objects::complete_scan(&scan, owner.pid, &owner.signature)
        .ok_or("本局对象名单不完整，请重新扫描")?;
    let mut out = entries
        .iter()
        .map(|o| Object::from_value(o, d.2 as usize, d.3 as usize))
        .collect::<Option<Vec<_>>>()
        .ok_or("本局独立对象信息不完整")?;
    out.sort();
    Ok(out)
}

// Serialize only structure actions. Other pages may continue to read data.
// A one-use confirmation never contains editable cells or caller addresses.
#[derive(Clone)]
struct Confirmation {
    key: String,
    owner: Owner,
    index: u32,
    token: String,
    created: Instant,
}
impl Confirmation {
    fn consume(
        slot: &mut Option<Self>,
        owner: &Owner,
        index: u32,
        token: &str,
        key: &str,
    ) -> Result<()> {
        if !slot.as_ref().is_some_and(|c| c.key == key) {
            return Err("请重新预览结构，确认已失效".into());
        }
        let c = slot.take().unwrap();
        if c.owner != *owner
            || c.index != index
            || c.token != token
            || c.created.elapsed() > Duration::from_secs(120)
        {
            return Err("预览已过期或本局已变化，请重新预览".into());
        }
        Ok(())
    }
}
// The game preserves the registration and can rebuild it on re-entry.
// Suppress a cleared registration only while *all* of its verified survivors
// and layers still match. A new room or changed world must be visible again.
#[derive(Default)]
struct Session {
    pending: Option<Confirmation>,
    creation: Option<generation::Authorization>,
    blueprint: Option<generation::Sample>,
    placed: generation::History,
    cleared: BTreeMap<u32, String>,
}
impl Session {
    fn fingerprint(plan: &plan::Plan, after: bool) -> String {
        let mut region = plan.before.clone();
        if after {
            let b = plan.registration.bounds;
            for t in &plan.targets {
                let pos = b.index(t.col as usize, t.row as usize);
                if t.bits & 1 != 0 {
                    region[pos].0 = EMPTY;
                }
                if t.bits & 2 != 0 {
                    region[pos].1 = EMPTY;
                }
            }
        }
        let objects = plan
            .surrounding
            .iter()
            .filter(|o| !after || !plan.members.iter().any(|m| &m.0 == *o))
            .collect::<Vec<_>>();
        crate::save_snapshots::digest(
            &serde_json::to_vec(&(&plan.owner, &plan.registration, region, objects))
                .expect("structure identity is serializable"),
        )
    }
    fn visible(&mut self, plan: &plan::Plan) -> bool {
        let index = plan.registration.index;
        if let Some(saved) = self.cleared.get(&index) {
            if *saved == Self::fingerprint(plan, false) {
                return false;
            }
            self.cleared.remove(&index);
        }
        true
    }
}
static ACTION: std::sync::LazyLock<Mutex<Session>> = std::sync::LazyLock::new(Default::default);
// Ordinary refreshes do no extra object scan unless a recorded layer
// appears to have changed. A busy editor always wins over this observation.
pub(crate) fn observe_map(
    p: &mut LiveProcess,
    signature: &str,
    session: Option<&str>,
    width: usize,
    front: &[i64],
    inner: &[i64],
) {
    let Some(session) = session else { return };
    let Ok(mut gate) = ACTION.try_lock() else {
        return;
    };
    let owner = Owner {
        pid: p.pid,
        signature: signature.into(),
        world_session: session.into(),
    };
    if gate.placed.changed_on_map(&owner, width, front, inner) {
        if let Ok(frame) = Frame::read(p, &owner) {
            gate.placed.connect(p, &frame);
        }
    }
}

// User edits and structural operations take the same outer lock first.
// The map editor drops its own frame lock before delivering changed words.
pub(crate) struct EditGuard(std::sync::MutexGuard<'static, Session>);

pub(crate) fn edit_guard() -> Result<EditGuard> {
    ACTION
        .try_lock()
        .map(EditGuard)
        .map_err(|_| "正在核对地图结构，请稍后再操作".into())
}
impl EditGuard {
    pub(crate) fn changed(
        &mut self,
        p: &mut LiveProcess,
        pid: u32,
        signature: &str,
        session: &str,
        changes: &[(u32, u32, u8)],
        reply: &mut Value,
    ) {
        if changes.is_empty() || p.read_only_build() != Some(STEAM_27594712) {
            return;
        }
        self.0.pending = None;
        self.0.creation = None;
        let owner = Owner {
            pid,
            signature: signature.into(),
            world_session: session.into(),
        };
        if let Err(reason) = self.0.placed.edited(p, &owner, changes) {
            reply["history_warning"] = json!(reason);
        }
    }
}

fn open() -> Result<LiveProcess> {
    LiveProcess::attach(crate::GAME_EXE).map_err(|e| e.to_string())
}
fn map_ready() -> Result<()> {
    if crate::map_write_guard("请先开启地图编辑").is_some() {
        Err("请先开启地图编辑".into())
    } else {
        Ok(())
    }
}
fn survey(p: &mut LiveProcess, owner: &Owner) -> Result<(Frame, Vec<plan::Plan>)> {
    let dims = owner.require(p)?;
    let root = std::path::PathBuf::from(p.image_path().ok_or("无法读取游戏目录")?);
    let levels = root.parent().ok_or("无法读取游戏目录")?.join("Levels");
    let frame = Frame::read(p, owner)?;
    let names = crate::map_edit::structure_names(p, dims.1)?;
    let catalog = crate::get_structure_catalog();
    let library = models::Library::load(
        &levels,
        catalog["rows"].as_array().ok_or("内嵌结构目录缺失")?,
        &frame.registrations,
        &names,
    );
    let plans = plan::project(&frame, &library)?;
    if owner.require(p)? != dims {
        return Err(CHANGED.into());
    }
    Ok((frame, plans))
}

fn selected(
    history: &mut generation::History,
    p: &mut LiveProcess,
    owner: &Owner,
    index: u32,
    token: &str,
) -> Result<(Frame, plan::Plan)> {
    if token.len() != 64 {
        return Err(CHANGED.into());
    }
    let (frame, mut plans) = survey(p, owner)?;
    history.connect(p, &frame);
    history.require_live(index)?;
    history.protect_rooms(&mut plans)?;
    plans.extend(history.plans(&frame)?);
    let plan = plans
        .into_iter()
        .find(|plan| plan.registration.index == index)
        .ok_or(CHANGED)?;
    plan.require(index, token)?;
    execute::preflight(p, &plan)?;
    Ok((frame, plan))
}
fn result(r: Result<Value>) -> Value {
    r.unwrap_or_else(|s| json!({"ok":false,"error":s,"submitted":false}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn scan_structure_sites(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    let owner = Owner {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    result((|| {
        let mut gate = ACTION.try_lock().map_err(|_| "正在核对结构，请稍后刷新")?;
        gate.pending = None;
        gate.creation = None;
        gate.blueprint = None;
        let mut p = open()?;
        let (frame, mut plans) = survey(&mut p, &owner)?;
        gate.placed.connect(&mut p, &frame);
        gate.placed.protect_rooms(&mut plans)?;
        let empty = frame.registrations.len() - plans.len();
        let count = plans.len();
        let mut sites: Vec<_> = gate
            .placed
            .plans(&frame)?
            .into_iter()
            .map(|p| p.site)
            .collect();
        let added = sites.len();
        sites.extend(
            plans
                .into_iter()
                .filter(|p| gate.visible(p))
                .map(|p| p.site),
        );
        let mut reply = json!({"ok":true,"sites":sites,"empty_count":empty,"cleared_count":count+added-sites.len()});
        gate.placed.report(&mut reply);
        owner.require(&mut p)?;
        Ok(owner.stamp(reply))
    })())
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_structure_removal(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
    record_index: u32,
    token: String,
) -> Value {
    let owner = Owner {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    result((|| {
        let mut gate = ACTION.try_lock().map_err(|_| "正在核对结构，请稍后预览")?;
        gate.pending = None;
        map_ready()?;
        crate::map_edit::structure::require_editor(
            owner.pid,
            &owner.signature,
            &owner.world_session,
        )?;
        let mut p = open()?;
        gate.creation = None;
        let (_, plan) = selected(&mut gate.placed, &mut p, &owner, record_index, &token)?;
        let key = crate::save_snapshots::unique_id();
        gate.pending = Some(Confirmation {
            key: key.clone(),
            owner: owner.clone(),
            index: record_index,
            token,
            created: Instant::now(),
        });
        Ok(owner.stamp(json!({"ok":true,"site":plan.site,"confirmation":key})))
    })())
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_structure_removal(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
    record_index: u32,
    token: String,
    confirmation: String,
) -> Value {
    let owner = Owner {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    result((|| {
        let mut gate = ACTION
            .try_lock()
            .map_err(|_| "已有结构操作在进行，请等待结果")?;
        Confirmation::consume(
            &mut gate.pending,
            &owner,
            record_index,
            &token,
            &confirmation,
        )?;
        crate::map_edit::structure::require_editor(
            owner.pid,
            &owner.signature,
            &owner.world_session,
        )?;
        map_ready()?;
        let _entity = crate::special_entities::ENTITY_LOCK
            .try_lock()
            .map_err(|_| "其他对象操作尚未结束，请稍后重试")?;
        let mut p = open()?;
        let (frame, plan) = selected(&mut gate.placed, &mut p, &owner, record_index, &token)?;
        let mut receipt = execute::apply(&mut p, &frame, &plan);
        if plan.restore.is_some() {
            gate.placed.settle(&plan, &mut receipt);
        } else if receipt["verified"] == true {
            gate.cleared
                .insert(record_index, Session::fingerprint(&plan, true));
        }
        Ok(owner.stamp(receipt))
    })())
}

#[cfg(test)]
mod live_tests {
    use super::*;
    #[test]
    #[ignore = "Read current room footprints and verify serials without changing the world"]
    fn survey_world_without_applying() {
        let mut p = open().unwrap();
        let (owner, _) = Owner::current(&mut p).unwrap();
        let (frame, plans) = survey(&mut p, &owner).unwrap();
        println!("rooms={} shown={}", frame.registrations.len(), plans.len());
        for plan in &plans {
            println!("{} {} {} · {} / {} cells, {} layers, {} fixtures, {} preserved layers. status={} {}",
                plan.registration.index,plan.site["file"],plan.site["basis"],plan.targets.len(),plan.before.len(),
                plan.layer_count(),plan.members.len(),plan.site["kept_layers"],plan.site["ready"],plan.site["note"]);
            if plan.site["ready"] == true {
                execute::preflight(&mut p, plan).unwrap();
                plan.require(plan.registration.index, plan.token()).unwrap();
                let fresh = Frame::read(&mut p, &owner).unwrap();
                execute::check_context(&frame, &fresh, plan, 0, false).unwrap();
                let _copy = execute::rehearsal(&frame, plan);
            }
        }
    }
}
