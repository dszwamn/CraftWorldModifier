//! Map edits share an owner and keep session-local originals per tile and layer.
//! Never copy the rest of a row from the last scan.
use super::{
    map_dimensions, map_signature, world_session, MapDimensions, MAP_SAFE_EDIT_LIMIT,
    MAP_WRITE_ENABLED,
};
use ctw_memory::{LiveProcess, MemorySource};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{atomic::Ordering, Mutex},
};

const EMPTY: u16 = u16::MAX;
// catalog::table accepts at most 16,384 slots. A stray value in a scan
// must not turn into a selectable inner block, even via the front palette.
const INNER_ID_LIMIT: u16 = 16_384;
const BYTES: usize = 32;
type Result<T> = std::result::Result<T, String>;
type LayerChanges = Vec<(u32, u32, u8)>;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Owner {
    pid: u32,
    signature: String,
    world_session: String,
}
impl Owner {
    fn new(pid: u32, signature: String, world_session: String) -> Result<Self> {
        if pid == 0
            || signature.is_empty()
            || world_session.len() != 64
            || !world_session.bytes().all(|v| v.is_ascii_hexdigit())
        {
            return Err("请重新读取当前地图".into());
        }
        Ok(Self {
            pid,
            signature,
            world_session,
        })
    }
    fn current(p: &mut LiveProcess) -> Result<(Self, MapDimensions)> {
        if !ctw_memory::supports_steam_write(p.read_only_build()) {
            return Err("当前版本不支持地图编辑".into());
        }
        let (pid, base) = (p.pid, p.base);
        let dims = map_dimensions(p, base)?;
        let (data, _, w, h, x, y) = dims;
        let sig = map_signature(data, w, h, x, y);
        let owner = Self::new(pid, sig, world_session::identity(pid, base, dims))?;
        Ok((owner, dims))
    }
    fn stamp(&self, reply: &mut Value) {
        reply["pid"] = json!(self.pid);
        reply["signature"] = json!(self.signature);
        reply["world_session"] = json!(self.world_session);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Point {
    row: u32,
    col: u32,
}
impl Point {
    fn address(self, dims: MapDimensions) -> Result<u32> {
        let (data, _, width, height, _, _) = dims;
        if !(1..=1000).contains(&width)
            || !(1..=1000).contains(&height)
            || self.row >= height as u32
            || self.col >= width as u32
        {
            return Err("所选格已超出地图范围".into());
        }
        let offset = (self.row * width as u32 + self.col) * BYTES as u32;
        data.checked_add(offset)
            .filter(|a| a.checked_add(BYTES as u32).is_some())
            .ok_or_else(|| "地图尺寸异常".to_string())
    }
    fn note(self, message: &str) -> String {
        format!("格 ({}, {}) {message}", self.col, self.row)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Record {
    original: u16,
    current: u16,
}

#[derive(Default)]
struct Editor {
    owner: Option<Owner>,
    enabled: bool,
    palette: BTreeSet<u16>,
    inner_palette: BTreeSet<u16>,
    undo_area: Option<area::Undo>,
    history: BTreeMap<Point, Record>,
    inner_history: BTreeMap<Point, Record>,
    user_changes: Option<LayerChanges>,
    registry: BTreeMap<u16, catalog::Block>,
}
static EDITOR: Mutex<Editor> = Mutex::new(Editor {
    owner: None,
    enabled: false,
    palette: BTreeSet::new(),
    inner_palette: BTreeSet::new(),
    undo_area: None,
    history: BTreeMap::new(),
    inner_history: BTreeMap::new(),
    user_changes: None,
    registry: BTreeMap::new(),
});

impl Editor {
    fn observe(&mut self, owner: Owner, front: impl Iterator<Item = u16>) {
        if self.owner.as_ref() != Some(&owner) {
            *self = Self {
                owner: Some(owner),
                ..Self::default()
            };
        }
        self.palette.extend(front.filter(|&id| id != EMPTY));
    }
    fn require(&self, request: &Owner, current: &Owner) -> Result<()> {
        if !self.enabled {
            return Err("请先开启地图编辑".into());
        }
        if self.owner.as_ref() != Some(request) || request != current {
            return Err("当前世界或地图已更换，请刷新并重新选择方块".into());
        }
        Ok(())
    }
    fn edits(&self) -> Vec<Value> {
        self.history
            .iter()
            .map(|(q, r)| json!({"row":q.row,"col":q.col,"front":r.current,"original":r.original}))
            .collect()
    }
    fn inner_edits(&self) -> Vec<Value> {
        self.inner_history
            .iter()
            .map(|(q, r)| json!({"row":q.row,"col":q.col,"inner":r.current,"original":r.original}))
            .collect()
    }
    fn allows_target(&self, id: u16, inner: bool) -> bool {
        if id == EMPTY {
            return true;
        }
        if inner && id >= INNER_ID_LIMIT {
            return false;
        }
        (inner && self.inner_palette.contains(&id)) || catalog::selectable(self, id)
    }
    fn capture_changes(
        &mut self,
        operation: impl FnOnce(&mut Self) -> Result<Value>,
    ) -> Result<(Value, LayerChanges)> {
        self.user_changes = Some(Vec::new());
        let result = operation(self);
        let changes = self.user_changes.take().unwrap_or_default();
        result.map(|value| (value, changes))
    }
    fn remember(&mut self, change: &Change) {
        let p = change.point;
        let mut bits = 0;
        for (bit, history, from, to) in [
            (1, &mut self.history, first(&change.old), first(&change.new)),
            (
                2,
                &mut self.inner_history,
                inner(&change.old),
                inner(&change.new),
            ),
        ] {
            if from == to {
                continue;
            }
            // A restore still protects the layer even when its history disappears.
            bits |= bit;
            let original = history
                .get(&p)
                .filter(|r| r.current == from)
                .map_or(from, |r| r.original);
            if original == to {
                history.remove(&p);
            } else {
                history.insert(
                    p,
                    Record {
                        original,
                        current: to,
                    },
                );
            }
        }
        if bits != 0 {
            if let Some(changes) = &mut self.user_changes {
                changes.push((p.col, p.row, bits));
            }
        }
    }
    fn run<M: MemorySource>(
        &mut self,
        mem: &mut M,
        dims: MapDimensions,
        cells: &[Cell],
        restore: bool,
    ) -> Result<Value> {
        if cells.is_empty() || cells.len() > MAP_SAFE_EDIT_LIMIT || (restore && cells.len() != 1) {
            return Err(format!(
                "请选择 1 至 {MAP_SAFE_EDIT_LIMIT} 个格子，恢复操作每次只处理一格"
            ));
        }
        let mut visited = BTreeSet::new();
        let mut changes = Vec::with_capacity(cells.len());
        for c in cells {
            let point = Point {
                row: c.row,
                col: c.col,
            };
            if !visited.insert(point) {
                return Err(point.note("被重复提交"));
            }
            let addr = point.address(dims)?;
            let old = read_cell(mem, addr).ok_or_else(|| point.note("读取失败，未写入"))?;
            let before = first(&old);
            if before != c.expected_front {
                return Err(point.note("前景已变化，请刷新后重试"));
            }
            if restore {
                if self.history.get(&point)
                    != Some(&Record {
                        original: c.front,
                        current: before,
                    })
                {
                    return Err(point.note("原格记录已变化，未恢复"));
                }
            } else if !self.allows_target(c.front, false) {
                return Err(point.note("所选方块不在当前地图前景目录中"));
            }
            let new = c.prepare(&old).map_err(|message| point.note(message))?;
            if inner(&new) != inner(&old) && !self.allows_target(inner(&new), true) {
                return Err(point.note("所选方块不在当前地图内层目录中"));
            }
            changes.push(Change {
                point,
                addr,
                old,
                new,
            });
        }

        let changed = self.commit(mem, &changes)?;
        let mut result =
            json!({"ok":true,"verified":true,"mismatched":0,"cells":cells.len(),"changed":changed});
        if changes.len() == 1 {
            let c = &changes[0];
            result["row"] = json!(c.point.row);
            result["col"] = json!(c.point.col);
            result["before"] = json!(first(&c.old));
            result["front"] = json!(first(&c.new));
            result["original"] = json!(self
                .history
                .get(&c.point)
                .map_or(first(&c.new), |r| r.original));
        }
        Ok(result)
    }
    fn run_inner(
        &mut self,
        mem: &mut impl MemorySource,
        dims: MapDimensions,
        point: Point,
        target: u16,
        expected: u16,
        restore: bool,
    ) -> Result<Value> {
        let addr = point.address(dims)?;
        let old = read_cell(mem, addr).ok_or_else(|| point.note("读取失败，未写入"))?;
        let before = inner(&old);
        if before != expected {
            return Err(point.note("内层已变化，请刷新后重试"));
        }
        if restore
            && self.inner_history.get(&point)
                != Some(&Record {
                    original: target,
                    current: before,
                })
        {
            return Err(point.note("内层原格记录已变化，未恢复"));
        }
        if !self.allows_target(target, true) {
            return Err(point.note("所选方块不在当前地图内层目录中"));
        }
        if !self.inner_palette.contains(&target) {
            catalog::verify_ids(mem, dims, self, std::iter::once(target))?;
        }
        let mut new = old;
        new[2..4].copy_from_slice(&target.to_le_bytes());
        let changed = self.commit(
            mem,
            &[Change {
                point,
                addr,
                old,
                new,
            }],
        )?;
        let original = self
            .inner_history
            .get(&point)
            .filter(|r| r.current == target)
            .map_or(target, |r| r.original);
        Ok(
            json!({"ok":true,"verified":true,"row":point.row,"col":point.col,
            "before":before,"inner":target,"original":original,"changed":changed}),
        )
    }
    fn commit(&mut self, mem: &mut impl MemorySource, changes: &[Change]) -> Result<usize> {
        // Validate every input before the first write. Keep the complete old
        // image until readback, but only write the bytes explicitly changed.
        let mut completed = 0usize;
        let mut changed = 0usize;
        let attempt = (|| -> Result<()> {
            for change in changes {
                if read_cell(mem, change.addr) != Some(change.old) {
                    return Err(change.point.note("内容已变化"));
                }
                completed += 1;
                if change.old != change.new {
                    change.write(mem, false)?;
                    changed += 1;
                }
            }
            for change in changes {
                if read_cell(mem, change.addr) != Some(change.new) {
                    return Err(change.point.note("保存读回不一致"));
                }
            }
            Ok(())
        })();
        if let Err(e) = attempt {
            let mut failed = vec![];
            for c in changes[..completed].iter().rev() {
                if c.old == c.new {
                    continue;
                }
                let _ = c.write(mem, true);
                if read_cell(mem, c.addr) != Some(c.old) {
                    failed.push(format!("({}, {})", c.point.col, c.point.row));
                }
            }
            if failed.is_empty() {
                return Err(format!("{e}，原格已核对，未保留此次更改"));
            }
            return Err(format!(
                "{e}，以下格子未确认恢复，请刷新核对：{}",
                failed.join("、")
            ));
        }
        if changed > 0 {
            self.undo_area = None;
        }
        for c in changes {
            self.remember(c);
        }
        Ok(changed)
    }
}

fn first(bytes: &[u8; BYTES]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}
fn inner(bytes: &[u8; BYTES]) -> u16 {
    u16::from_le_bytes([bytes[2], bytes[3]])
}
fn read_cell(m: &impl MemorySource, addr: u32) -> Option<[u8; BYTES]> {
    m.read(addr, BYTES).ok()?.try_into().ok()
}
#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(super) struct Cell {
    row: u32,
    col: u32,
    front: u16,
    expected_front: u16,
    // Existing fill requests include snapshots of the non-target layers.
    // Treat them as guards unless an original is explicitly supplied.
    inner: Option<u16>,
    bg: Option<i32>,
    expected_inner: Option<u16>,
    expected_bg: Option<i32>,
    preserve_water: Option<bool>,
    water: Option<u8>,
    expected_water: Option<u8>,
}
impl Cell {
    fn prepare(&self, old: &[u8; BYTES]) -> std::result::Result<[u8; BYTES], &'static str> {
        let mut new = *old;
        new[..2].copy_from_slice(&self.front.to_le_bytes());
        if let Some(v) = self.inner {
            if old[2..4] != self.expected_inner.unwrap_or(v).to_le_bytes() {
                return Err("内层已变化");
            }
            new[2..4].copy_from_slice(&v.to_le_bytes());
        }
        if let Some(v) = self.bg {
            if old[8..12] != self.expected_bg.unwrap_or(v).to_le_bytes() {
                return Err("背景已变化");
            }
            new[8..12].copy_from_slice(&v.to_le_bytes());
        }
        if self.preserve_water == Some(false) {
            let level = self.water.filter(|v| *v <= 31).ok_or("缺少有效水位")?;
            if self.expected_water != Some(old[12]) {
                return Err("水位已变化");
            }
            new[12] = (old[12] & 0x60) | 0x80 | level;
        } else if self.water.is_some() {
            return Err("保留水位时不能指定新水位");
        }
        Ok(new)
    }
}
struct Change {
    point: Point,
    addr: u32,
    old: [u8; BYTES],
    new: [u8; BYTES],
}
impl Change {
    fn write(&self, m: &mut impl MemorySource, undo: bool) -> Result<()> {
        let data = if undo { &self.old } else { &self.new };
        let mut failed = false;
        for range in [0..2, 2..4, 8..9, 9..12, 12..13] {
            if self.old[range.clone()] == self.new[range.clone()] {
                continue;
            }
            if m.write(self.addr + range.start as u32, &data[range])
                .is_err()
            {
                failed = true;
                if !undo {
                    break;
                }
            }
        }
        if failed {
            Err(self.point.note("写入中断"))
        } else {
            Ok(())
        }
    }
}

fn editor() -> Result<std::sync::MutexGuard<'static, Editor>> {
    EDITOR
        .lock()
        .map_err(|_| "地图编辑器暂不可用，请重新打开工具".to_string())
}
fn publish(editor: &Editor) {
    MAP_WRITE_ENABLED.store(editor.enabled, Ordering::SeqCst);
}
pub(super) fn observe(
    pid: u32,
    signature: &str,
    world: Option<&str>,
    front: &[i64],
    inner: &[i64],
) -> Value {
    let Ok(mut edit) = editor() else {
        return json!({});
    };
    if let Ok(owner) = Owner::new(
        pid,
        signature.to_owned(),
        world.unwrap_or_default().to_owned(),
    ) {
        edit.observe(owner, front.iter().filter_map(|v| u16::try_from(*v).ok()));
        edit.inner_palette.extend(
            inner
                .iter()
                .filter_map(|v| u16::try_from(*v).ok())
                .filter(|v| *v < INNER_ID_LIMIT),
        );
    } else {
        *edit = Editor::default();
    }
    publish(&edit);
    json!({"enabled":edit.enabled,"edits":edit.edits(),"palette":edit.palette,
        "inner":edit.inner_palette, "inner_edits":edit.inner_edits(),
        "undo":edit.undo_area.as_ref().map(area::Undo::summary)})
}
fn connect() -> Result<LiveProcess> {
    LiveProcess::attach(crate::GAME_EXE).map_err(|e| e.to_string())
}
fn response(result: Result<Value>) -> Value {
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn set_map_write_enabled(
    enabled: bool,
    expected_pid: Option<u32>,
    expected_signature: Option<String>,
    expected_world_session: Option<String>,
) -> Value {
    response((|| {
        let mut edit = editor()?;
        edit.enabled = false;
        publish(&edit);
        let mut reply = json!({"ok":true,"write_enabled":enabled,"edit_limit":MAP_SAFE_EDIT_LIMIT});
        if enabled {
            let request = Owner::new(
                expected_pid.unwrap_or(0),
                expected_signature.unwrap_or_default(),
                expected_world_session.unwrap_or_default(),
            )?;
            let mut p = connect()?;
            let (now, dims) = Owner::current(&mut p)?;
            if request != now || edit.owner.as_ref() != Some(&now) {
                return Err("当前地图已变化，请刷新后再开启编辑".into());
            }
            edit.enabled = true;
            publish(&edit);
            now.stamp(&mut reply);
            reply["width"] = json!(dims.2);
            reply["height"] = json!(dims.3);
        }
        Ok(reply)
    })())
}

fn submit(request: Owner, cells: &[Cell], restore: bool) -> Result<Value> {
    with_user_frame(request, |edit, process, frame| {
        if !restore {
            catalog::ensure_targets(process, frame, edit, cells)?;
        }
        edit.run(process, frame, cells, restore)
    })
}

fn begin_edit(
    request: &Owner,
) -> Result<(
    std::sync::MutexGuard<'static, Editor>,
    LiveProcess,
    MapDimensions,
)> {
    let edit = editor()?;
    if !edit.enabled {
        return Err("请先开启地图编辑".into());
    }
    let mut process = connect()?;
    let (now, dims) = Owner::current(&mut process)?;
    edit.require(request, &now)?;
    Ok((edit, process, dims))
}

fn with_user_edit(
    request: &Owner,
    operation: impl FnOnce(&mut Editor, &mut LiveProcess, MapDimensions) -> Result<Value>,
) -> Result<Value> {
    let mut placements = crate::structure_sites::edit_guard()?;
    let (mut edit, mut process, dims) = begin_edit(request)?;
    let (mut result, changes) = edit.capture_changes(|edit| operation(edit, &mut process, dims))?;
    drop(edit);
    request.stamp(&mut result);
    if !changes.is_empty() {
        placements.changed(
            &mut process,
            request.pid,
            &request.signature,
            &request.world_session,
            &changes,
            &mut result,
        );
    }
    Ok(result)
}

fn in_frame(
    request: &Owner,
    edit: &mut Editor,
    process: &mut LiveProcess,
    dims: MapDimensions,
    operation: impl FnOnce(&mut Editor, &mut LiveProcess, MapDimensions) -> Result<Value>,
) -> Result<Value> {
    // Only data comparisons, bounded writes and their readback share a
    // single frame. UI, file I/O and full map reads stay outside.
    let _pause = process.suspend().map_err(|e| e.to_string())?;
    let (actual, frame) = Owner::current(process)?;
    edit.require(request, &actual)?;
    if frame != dims {
        return Err("地图已经切换，请刷新".into());
    }
    operation(edit, process, frame)
}

fn with_user_frame(
    request: Owner,
    operation: impl FnOnce(&mut Editor, &mut LiveProcess, MapDimensions) -> Result<Value>,
) -> Result<Value> {
    with_user_edit(&request, |edit, process, dims| {
        in_frame(&request, edit, process, dims, operation)
    })
}

// Blueprint and structure operations manage their own placement records.
fn with_frame(
    request: Owner,
    operation: impl FnOnce(&mut Editor, &mut LiveProcess, MapDimensions) -> Result<Value>,
) -> Result<Value> {
    let (mut edit, mut process, dims) = begin_edit(&request)?;
    let mut result = in_frame(&request, &mut edit, &mut process, dims, operation)?;
    request.stamp(&mut result);
    Ok(result)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn map_replace_front(
    row: u32,
    col: u32,
    front_id: u16,
    expected_front: u16,
    restore: bool,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    let cell = Cell {
        row,
        col,
        front: front_id,
        expected_front,
        ..Cell::default()
    };
    response(
        Owner::new(expected_pid, expected_signature, expected_world_session)
            .and_then(|owner| submit(owner, &[cell], restore)),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn map_replace_inner(
    row: u32,
    col: u32,
    inner_id: u16,
    expected_inner: u16,
    restore: bool,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    response(
        Owner::new(expected_pid, expected_signature, expected_world_session).and_then(|owner| {
            with_user_frame(owner, |edit, process, frame| {
                edit.run_inner(
                    process,
                    frame,
                    Point { row, col },
                    inner_id,
                    expected_inner,
                    restore,
                )
            })
        }),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn map_apply_cells(
    cells: Vec<Cell>,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    response(
        Owner::new(expected_pid, expected_signature, expected_world_session)
            .and_then(|owner| submit(owner, &cells, false)),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn map_block_catalog(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    response(
        Owner::new(expected_pid, expected_signature, expected_world_session)
            .and_then(catalog::fetch),
    )
}

pub(crate) mod area;
mod catalog;
pub(crate) mod structure;
pub(crate) mod blueprint;

pub(super) fn structure_names(m: &LiveProcess, world: u32) -> Result<BTreeMap<u16, String>> {
    catalog::structure_names(m, world)
}

#[cfg(test)]
mod tests;
