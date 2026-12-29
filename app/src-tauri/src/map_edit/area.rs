//! Live edits of a rectangle or a normalized list of horizontal runs.
//! The caller supplies values of the selected
//! fields in row-major order. Derive affected cells here before any writes.
use super::*;
use std::sync::atomic::AtomicU64;

#[derive(Clone, Debug, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Bounds {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
    // Absent for a full rectangle. Never reinterpret a malformed mask as
    // a request for all the cells inside its bounding box.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "read_runs"
    )]
    runs: Option<Vec<[u32; 3]>>,
}

fn read_runs<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> std::result::Result<Option<Vec<[u32; 3]>>, D::Error> {
    Vec::<[u32; 3]>::deserialize(de).map(Some)
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Fill,
    Replace,
    Clear,
    Environment,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Layer {
    target: u16,
    source: Option<u16>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Expected {
    front: Option<Vec<u16>>,
    inner: Option<Vec<u16>>,
    water: Option<Vec<u8>>,
    explored: Option<Vec<u8>>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Plan {
    bounds: Bounds,
    mode: Mode,
    front: Option<Layer>,
    inner: Option<Layer>,
    water: Option<u8>,
    explored: Option<bool>,
    expected: Expected,
    changes: usize,
}

pub(super) struct Undo {
    id: u64,
    bounds: Bounds,
    changes: Vec<Change>,
}
impl Undo {
    pub(super) fn summary(&self) -> Value {
        json!({"id":self.id, "bounds":self.bounds, "changes":self.changes.len()})
    }
}
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl Bounds {
    fn dimensions(&self, dims: MapDimensions) -> Result<(usize, usize)> {
        if self.right < self.left || self.bottom < self.top {
            return Err("框选范围无效".into());
        }
        Point {
            row: self.bottom,
            col: self.right,
        }
        .address(dims)?;
        let width = (self.right - self.left + 1) as usize;
        let rectangle = width
            .checked_mul((self.bottom - self.top + 1) as usize)
            .ok_or("选区过大")?;
        let Some(runs) = &self.runs else {
            return Ok((width, rectangle));
        };
        let invalid = "多选范围不完整、重复或超出边界，请重新框选";
        if runs.is_empty()
            || runs.len() > rectangle
            || runs[0][0] != self.top
            || runs[runs.len() - 1][0] != self.bottom
        {
            return Err(invalid.into());
        }
        let (mut prev, mut size, mut left, mut right) = (None, 0usize, self.right, self.left);
        for &[y, a, b] in runs {
            if a > b
                || a < self.left
                || b > self.right
                || y < self.top
                || y > self.bottom
                || prev.is_some_and(|(row, end): (u32, u32)| {
                    y < row || y == row && a <= end.saturating_add(1)
                })
            {
                return Err(invalid.into());
            }
            size = size.checked_add((b - a + 1) as usize).ok_or(invalid)?;
            left = left.min(a);
            right = right.max(b);
            prev = Some((y, b));
        }
        if left != self.left || right != self.right || size >= rectangle {
            return Err(invalid.into());
        }
        Ok((width, size))
    }

    fn spans(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        let full = (self.top..=self.bottom)
            .take_while(|_| self.runs.is_none())
            .map(|y| [y, self.left, self.right]);
        full.chain(self.runs.iter().flatten().copied())
    }
}

fn expected_len<T>(values: &Option<Vec<T>>, active: bool, len: usize) -> bool {
    values.as_ref().map(Vec::len) == active.then_some(len)
}
impl Plan {
    fn check(&self, dims: MapDimensions, edit: &Editor) -> Result<(usize, usize)> {
        let (width, size) = self.bounds.dimensions(dims)?;
        let blocks = self.front.is_some() || self.inner.is_some();
        let env = self.water.is_some() || self.explored.is_some();
        if self.mode == Mode::Environment {
            if blocks || !env || self.water.is_some_and(|level| level > 31) {
                return Err("请指定有效水位或探索状态".into());
            }
        } else if !blocks || env {
            return Err("请选择方块图层，水位与探索请单独设置".into());
        }
        for (inner, layer) in [(false, self.front), (true, self.inner)] {
            let Some(layer) = layer else { continue };
            if (self.mode == Mode::Clear) != (layer.target == EMPTY)
                || (self.mode == Mode::Replace) != layer.source.is_some()
            {
                return Err("替换条件或目标与当前模式不符".into());
            }
            if !edit.allows_target(layer.target, inner) {
                return Err(format!("方块 #{} 不在当前世界可用目录", layer.target));
            }
        }
        let old = &self.expected;
        if self.changes > size
            || !expected_len(&old.front, self.front.is_some(), size)
            || !expected_len(&old.inner, self.inner.is_some(), size)
            || !expected_len(&old.water, self.water.is_some(), size)
            || !expected_len(&old.explored, self.explored.is_some(), size)
            || old.water.iter().flatten().any(|v| *v > 31)
            || old.explored.iter().flatten().any(|v| *v > 1)
        {
            return Err("选区格数、图层或原值不完整，请重新框选".into());
        }
        Ok((width, size))
    }

    fn verify_targets(
        &self,
        m: &impl MemorySource,
        dims: MapDimensions,
        edit: &Editor,
    ) -> Result<()> {
        let inner = self
            .inner
            .filter(|v| !edit.inner_palette.contains(&v.target));
        catalog::verify_ids(
            m,
            dims,
            edit,
            [self.front, inner].into_iter().flatten().map(|l| l.target),
        )
    }
    fn change(&self, point: Point, old: [u8; BYTES], index: usize) -> Result<[u8; BYTES]> {
        let mut new = old;
        for (offset, layer, values) in [
            (0, self.front, &self.expected.front),
            (2, self.inner, &self.expected.inner),
        ] {
            let (Some(layer), Some(values)) = (layer, values) else {
                continue;
            };
            let before = u16::from_le_bytes([old[offset], old[offset + 1]]);
            if before != values[index] {
                return Err(point.note(if offset == 0 {
                    "前景已变化，请重新预览"
                } else {
                    "内层已变化，请重新预览"
                }));
            }
            if layer.source.is_none_or(|value| before == value) {
                new[offset..offset + 2].copy_from_slice(&layer.target.to_le_bytes());
            }
        }
        if let (Some(level), Some(values)) = (self.water, &self.expected.water) {
            let before = old[12] & 31;
            if before != values[index] {
                return Err(point.note("水位已变化，请重新预览"));
            }
            if before != level {
                new[12] = old[12] & 0x60 | 0x80 | level;
            }
        }
        if let (Some(explored), Some(values)) = (self.explored, &self.expected.explored) {
            if u8::from(old[8] & 2 == 0) != values[index] {
                return Err(point.note("探索状态已变化，请重新预览"));
            }
            new[8] = if explored { old[8] & !2 } else { old[8] | 2 };
        }
        Ok(new)
    }
    // Read all selected cells before the first change, including source
    // mismatches. There is no caller-provided list of arbitrary destinations.
    fn prepare(
        &self,
        m: &impl MemorySource,
        dims: MapDimensions,
        edit: &Editor,
    ) -> Result<Vec<Change>> {
        self.check(dims, edit)?;
        let mut output = Vec::with_capacity(self.changes);
        let mut index = 0;
        for [row, left, right] in self.bounds.spans() {
            let start = Point { row, col: left };
            let width = (right - left + 1) as usize;
            let address = start.address(dims)?;
            let buf = m
                .read(address, width * BYTES)
                .ok()
                .filter(|v| v.len() == width * BYTES)
                .ok_or_else(|| start.note("选区读取不完整，未写入"))?;
            for (dx, bytes) in buf.chunks_exact(BYTES).enumerate() {
                let old = bytes.try_into().unwrap();
                let point = Point {
                    row,
                    col: left + dx as u32,
                };
                let new = self.change(point, old, index)?;
                index += 1;
                if new != old {
                    output.push(Change {
                        point,
                        addr: address + (dx * BYTES) as u32,
                        old,
                        new,
                    });
                }
            }
        }
        if output.len() != self.changes {
            return Err("实际变化格数与预览不一致，请重新确认".into());
        }
        Ok(output)
    }
}

// Rebase precisely the fields to be written against the latest frame. Water
// propagation and unrelated gameplay flags must never be copied from a preview.
impl Change {
    fn projected(&self, live: [u8; BYTES], reverse: bool) -> Result<Self> {
        let (from, to) = if reverse {
            (&self.new, &self.old)
        } else {
            (&self.old, &self.new)
        };
        let conflict = || self.point.note("目标内容已变化，请刷新核对");
        let mut next = live;
        for start in [0, 2] {
            let end = start + 2;
            if from[start..end] != to[start..end] {
                if live[start..end] != from[start..end] {
                    return Err(conflict());
                }
                next[start..end].copy_from_slice(&to[start..end]);
            }
        }
        if (from[8] ^ to[8]) & 2 != 0 {
            if (from[8] ^ live[8]) & 2 != 0 {
                return Err(conflict());
            }
            next[8] = (live[8] & !2) | (to[8] & 2);
        }
        if (from[12] ^ to[12]) & 31 != 0 {
            if (from[12] ^ live[12]) & 31 != 0 {
                return Err(conflict());
            }
            next[12] = (live[12] & 0x60) | (to[12] & 0x9f);
        }
        Ok(Self {
            point: self.point,
            addr: self.addr,
            old: live,
            new: next,
        })
    }
    fn current(&self, m: &impl MemorySource, reverse: bool) -> Result<Self> {
        let live = read_cell(m, self.addr).ok_or_else(|| self.point.note("读取失败"))?;
        self.projected(live, reverse)
    }
}

// One bounded read for nearby cells. A full row of changes must not trigger
// hundreds of separate reads of the same map page. Only changed fields are
// ever written, and a short read stops the transaction.
fn batch_image(m: &impl MemorySource, changes: &[Change]) -> Result<Vec<[u8; BYTES]>> {
    let mut cells = Vec::with_capacity(changes.len());
    let mut rest = changes;
    while let Some(first) = rest.first() {
        let span = rest
            .iter()
            .take_while(|c| {
                c.addr
                    .checked_sub(first.addr)
                    .is_some_and(|n| (n as usize) < MAP_SAFE_EDIT_LIMIT * BYTES)
            })
            .count();
        let (run, tail) = rest.split_at(span);
        let len = (run[span - 1].addr - first.addr) as usize + BYTES;
        let image = m
            .read(first.addr, len)
            .ok()
            .filter(|b| b.len() == len)
            .ok_or_else(|| first.point.note("整段图层读取不完整"))?;
        for c in run {
            let offset = (c.addr - first.addr) as usize;
            let bytes = image
                .get(offset..offset + BYTES)
                .ok_or_else(|| c.point.note("图层位置已变化"))?;
            cells.push(bytes.try_into().unwrap());
        }
        rest = tail;
    }
    Ok(cells)
}

// Roll back a possibly partial write before its frame is released. Earlier
// batches use guarded inverse edits and never overwrite a third-party change.
fn run_batches<M: MemorySource, G>(
    m: &mut M,
    changes: &mut [Change],
    mut guard: impl FnMut(&mut M) -> Result<G>,
) -> Result<()> {
    let mut committed = 0;
    let mut unconfirmed = Vec::<Point>::new();
    let result = (|| -> Result<()> {
        for batch in changes.chunks_mut(MAP_SAFE_EDIT_LIMIT) {
            let _frame = guard(m)?;
            let cells = batch_image(m, batch)?;
            for (c, live) in batch.iter_mut().zip(cells) {
                *c = c.projected(live, false)?;
            }
            let mut started = 0;
            let result = (|| -> Result<()> {
                for c in batch.iter() {
                    started += 1;
                    c.write(m, false)?;
                }
                let written = batch_image(m, batch)?;
                for (c, live) in batch.iter().zip(written) {
                    if live != c.new {
                        return Err(c.point.note("写入读回不一致"));
                    }
                }
                Ok(())
            })();
            if let Err(e) = result {
                for c in batch[..started].iter().rev() {
                    let _ = c.write(m, true);
                    if read_cell(m, c.addr) != Some(c.old) {
                        unconfirmed.push(c.point);
                    }
                }
                return Err(e);
            }
            committed += batch.len();
        }
        Ok(())
    })();
    let Err(error) = result else { return Ok(()) };
    for batch in changes[..committed].rchunks(MAP_SAFE_EDIT_LIMIT) {
        let Ok(_frame) = guard(m) else {
            unconfirmed.extend(batch.iter().map(|c| c.point));
            continue;
        };
        for c in batch.iter().rev() {
            let Ok(inverse) = c.current(m, true) else {
                unconfirmed.push(c.point);
                continue;
            };
            // current(..., true) has already inverted the patch. Its new
            // projection contains the original layers plus the latest flags.
            let _ = inverse.write(m, false);
            if read_cell(m, c.addr) != Some(inverse.new) {
                unconfirmed.push(c.point);
            }
        }
    }
    if unconfirmed.is_empty() {
        return Err(format!("{error}。未保留本次改动"));
    }
    let examples = unconfirmed
        .iter()
        .take(5)
        .map(|p| format!("({}, {})", p.col, p.row))
        .collect::<Vec<_>>()
        .join("、");
    Err(format!(
        "{error}。{} 格未确认回退，请核对 {examples}",
        unconfirmed.len()
    ))
}

fn receipt(bounds: &Bounds, size: usize, changes: &[Change]) -> Value {
    let mut counts = [0usize; 4];
    for c in changes {
        for (k, range) in [0..2, 2..4, 12..13, 8..9].into_iter().enumerate() {
            if c.old[range.clone()] != c.new[range] {
                counts[k] += 1;
            }
        }
    }
    json!({"ok":true,"verified":true,"bounds":bounds,"cells":size,
        "changed":changes.len(),"batches":changes.len().div_ceil(MAP_SAFE_EDIT_LIMIT),
        "layers":{"front":counts[0],"inner":counts[1],"water":counts[2],"explored":counts[3]}})
}
pub(super) fn apply<M: MemorySource, G>(
    edit: &mut Editor,
    m: &mut M,
    dims: MapDimensions,
    plan: Plan,
    mut guard: impl FnMut(&mut M) -> Result<G>,
) -> Result<Value> {
    let mut entries = plan.prepare(m, dims, edit)?;
    let (_, size) = plan.bounds.dimensions(dims)?;
    run_batches(m, &mut entries, |m| {
        let frame = guard(m)?;
        plan.verify_targets(m, dims, edit)?;
        Ok(frame)
    })?;
    let mut result = receipt(&plan.bounds, size, &entries);
    if !entries.is_empty() {
        for c in &entries {
            edit.remember(c);
        }
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        edit.undo_area = Some(Undo {
            id,
            bounds: plan.bounds,
            changes: entries,
        });
        result["undo_id"] = json!(id);
    }
    Ok(result)
}

pub(super) fn undo<M: MemorySource, G>(
    edit: &mut Editor,
    m: &mut M,
    dims: MapDimensions,
    id: u64,
    guard: impl FnMut(&mut M) -> Result<G>,
) -> Result<Value> {
    let record = edit
        .undo_area
        .as_ref()
        .filter(|u| u.id == id)
        .ok_or("上一次范围记录已变化")?;
    let bounds = record.bounds.clone();
    let (_, size) = bounds.dimensions(dims)?;
    let mut entries = Vec::with_capacity(record.changes.len());
    for batch in record.changes.chunks(MAP_SAFE_EDIT_LIMIT) {
        for c in batch {
            if c.point.address(dims)? != c.addr {
                return Err("选区已不属于当前地图".into());
            }
        }
        let cells = batch_image(m, batch)?;
        for (c, live) in batch.iter().zip(cells) {
            entries.push(c.projected(live, true)?);
        }
    }
    run_batches(m, &mut entries, guard)?;
    for c in &entries {
        edit.remember(c);
    }
    edit.undo_area = None;
    Ok(receipt(&bounds, size, &entries))
}
// Keep the former command names for desktop integrations, but require the
// same expected fields and world identity as a rectangle. No blind row writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Whole {
    Fill,
    Clear,
    Explore,
}
fn check_world_request(plan: &Plan, dims: MapDimensions, kind: Whole) -> Result<()> {
    if dims.2 < 1
        || dims.3 < 1
        || plan.bounds.runs.is_some()
        || plan.bounds.left != 0
        || plan.bounds.top != 0
        || plan.bounds.right != dims.2 as u32 - 1
        || plan.bounds.bottom != dims.3 as u32 - 1
    {
        return Err("全图操作范围与当前世界尺寸不符，请刷新预览".into());
    }
    let valid = match kind {
        Whole::Fill => plan.mode == Mode::Fill,
        Whole::Clear => plan.mode == Mode::Clear,
        Whole::Explore => {
            plan.mode == Mode::Environment && plan.explored == Some(true) && plan.water.is_none()
        }
    };
    if !valid {
        return Err("全图操作类型与预览不符".into());
    }
    Ok(())
}

pub(crate) fn apply_whole(
    kind: Whole,
    plan: Plan,
    pid: u32,
    signature: String,
    session: String,
) -> Value {
    response(
        Owner::new(pid, signature, session)
            .and_then(|owner| execute(owner, Request::Whole(kind, plan))),
    )
}

enum Request {
    Whole(Whole, Plan),
    Apply(Plan),
    Undo(u64),
}
fn execute(request: Owner, operation: Request) -> Result<Value> {
    with_user_edit(&request, |edit, p, dims| {
        let guard = |p: &mut LiveProcess| {
            let pause = p.suspend().map_err(|e| e.to_string())?;
            let (now, frame) = Owner::current(p)?;
            if request != now || frame != dims {
                return Err("选区所属世界已变化，停止应用".into());
            }
            Ok(pause)
        };
        match operation {
            Request::Whole(kind, plan) => {
                check_world_request(&plan, dims, kind)?;
                apply(edit, p, dims, plan, guard)
            }
            Request::Apply(plan) => apply(edit, p, dims, plan, guard),
            Request::Undo(id) => undo(edit, p, dims, id, guard),
        }
    })
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn map_apply_selection(
    plan: Plan,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    response(
        Owner::new(expected_pid, expected_signature, expected_world_session)
            .and_then(|owner| execute(owner, Request::Apply(plan))),
    )
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn map_undo_selection(
    undo_id: u64,
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
) -> Value {
    response(
        Owner::new(expected_pid, expected_signature, expected_world_session)
            .and_then(|owner| execute(owner, Request::Undo(undo_id))),
    )
}
#[cfg(test)]
mod tests;
