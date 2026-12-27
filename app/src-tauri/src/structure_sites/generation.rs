//! A layout displayed on the canvas is never a write request. The only input to
//! commit is a short-lived, server-issued confirmation for a single verified plan.
use super::*;
use crate::map_edit::blueprint::Stamp;

mod archive;
mod attachments;
pub(crate) use attachments::{group as fixture_group, lookup as fixture_lookup};
#[cfg(test)]
mod catalog_tests;
mod commit;
mod history;
mod layout;
mod residents;
#[cfg(test)]
mod tests;
pub(crate) mod whole;
pub(super) use history::History;
use layout::{Layout, Placement, Request};

fn hash<T: Serialize>(value: &T) -> Result<String> {
    let bytes = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    Ok(crate::save_snapshots::digest(&bytes))
}
fn editing(o: &Owner) -> Result<()> {
    map_ready()?;
    crate::map_edit::structure::require_editor(o.pid, &o.signature, &o.world_session)
}
/// Constructed only after resolving a specific .map file. No IPC caller can
/// specify an arbitrary item name or a list of offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Fixture {
    owner: Owner,
    id: String,
    col: i32,
    row: i32,
    tile: Tile,
    template_front: Option<u16>,
    reviewed: bool,
    peer_id: Option<String>,
    peer: Option<Object>,
}
impl Fixture {
    fn for_commit(&self, added: &[Object]) -> Result<Self> {
        let mut copy = self.clone();
        let mut here = added
            .iter()
            .filter(|o| (o.col, o.row) == (self.col as usize, self.row as usize));
        match (&self.peer_id, here.next()) {
            (None, None) => {}
            (Some(id), Some(o))
                if self.reviewed
                    && o.id == *id
                    && o.addr != 0
                    && o.serial != 0
                    && o.registered
                    && here.next().is_none() =>
            {
                copy.peer = Some(o.clone())
            }
            _ => return Err(CHANGED.into()),
        }
        Ok(copy)
    }
    fn fits(&self, current: &Frame) -> bool {
        let (x, y) = (self.col as usize, self.row as usize);
        let mut here = current.objects.iter().filter(|o| (o.col, o.row) == (x, y));
        current.owner == self.owner
            && current.at(x, y) == Some(self.tile)
            && here.next() == self.peer.as_ref()
            && here.next().is_none()
            && self.peer.as_ref().map(|o| &o.id) == self.peer_id.as_ref()
            && (self.reviewed || (self.template_front.is_none() && self.peer.is_none()))
            && self.tile.0 == self.template_front.unwrap_or(EMPTY)
            && (layout::declared_fixture(&self.id)
                || (self.reviewed && attachments::extended(&self.id)))
            && (self.id != "pandora_chest" || !current.objects.iter().any(|o| o.id == self.id))
    }
    // Called both before submission and during the final queue check.
    // Existing player items cannot be used as the first member of a pair.
    pub(crate) fn cell_matches<'a>(
        &self,
        bytes: [u8; 4],
        here: impl Iterator<Item = &'a Value>,
    ) -> bool {
        let mut rows = here;
        let tile = (
            u16::from_le_bytes([bytes[0], bytes[1]]),
            u16::from_le_bytes([bytes[2], bytes[3]]),
        );
        if self.tile != tile || self.peer.as_ref().map(|o| &o.id) != self.peer_id.as_ref() {
            return false;
        }
        match (self.peer.as_ref(), rows.next()) {
            (None, None) => true,
            (Some(peer), Some(row)) if self.reviewed => {
                Object::from_value(row, usize::MAX, usize::MAX).as_ref() == Some(peer)
                    && rows.next().is_none()
            }
            _ => false,
        }
    }
    pub(crate) fn check(&self, p: &mut LiveProcess) -> Result<(&str, i32, i32)> {
        editing(&self.owner)?;
        let fresh = Frame::read(p, &self.owner)?;
        if !self.fits(&fresh) {
            return Err("附属对象落点已变化，请重新预览".into());
        }
        Ok((&self.id, self.col, self.row))
    }
}
pub(super) struct Sample {
    frame: Frame,
    token: String,
}
impl Sample {
    fn compare(&self, frame: &Frame, plan: &Placement) -> Result<()> {
        if self.frame.owner != frame.owner
            || self.token != plan.request.token
            || self.frame.width != frame.width
            || self.frame.registrations != frame.registrations
            || self.frame.region(plan.bounds)? != plan.before
            || self.frame.items(plan.bounds) != plan.old_objects
            || self.frame.near(plan.bounds) != frame.near(plan.bounds)
        {
            return Err("选点后地图或模板已变化，请刷新后重新选点".into());
        }
        Ok(())
    }
}
pub(super) struct Authorization {
    owner: Owner,
    plan: Placement,
    key: String,
    created: Instant,
}
impl Authorization {
    fn consume(
        slot: &mut Option<Self>,
        owner: &Owner,
        token: &str,
        key: &str,
    ) -> Result<Placement> {
        if key.is_empty() || !slot.as_ref().is_some_and(|a| a.key == key) {
            return Err("请先预览本次生成，确认已失效".into());
        }
        let a = slot.take().ok_or(CHANGED)?;
        if a.owner != *owner
            || a.plan.request.token != token
            || a.created.elapsed() > Duration::from_secs(120)
        {
            return Err("生成预览已过期或当前世界已变化，请重新预览".into());
        }
        Ok(a.plan)
    }
}
fn prepare(
    gate: &mut Session,
    p: &mut LiveProcess,
    owner: &Owner,
    r: Request,
) -> Result<(Frame, Placement)> {
    editing(owner)?;
    owner.require(p)?;

    let sample = gate
        .blueprint
        .as_ref()
        .filter(|s| s.token == r.token && &s.frame.owner == owner)
        .ok_or("请重新选择结构并预览落点")?;
    let frame = Frame::read(p, owner)?;
    gate.placed.connect(p, &frame);
    gate.placed.capacity()?;
    let layout = Layout::read(p, &frame, &gate.placed, &r.file, r.variant)?;
    let plan = Placement::plan(&frame, &layout, r)?;
    if plan.native.is_some() {
        let d = owner.require(p)?;
        whole::require_dry(p, d, plan.bounds)?;
    }
    sample.compare(&frame, &plan)?;
    Ok((frame, plan))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn get_structure_layout(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
    filename: String,
    variant: usize,
) -> Value {
    let owner = Owner {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    result((|| {
        let mut gate = ACTION
            .try_lock()
            .map_err(|_| "正在处理其他结构，请稍后重试")?;
        gate.creation = None;
        gate.blueprint = None;
        gate.pending = None;
        let mut p = open()?;
        let frame = Frame::read(&mut p, &owner)?;
        gate.placed.connect(&mut p, &frame);
        let layout = Layout::read(&mut p, &frame, &gate.placed, &filename, variant)?;
        let info = layout.public();
        gate.blueprint = Some(Sample {
            frame,
            token: layout.token,
        });
        Ok(owner.stamp(json!({"ok":true,"layout":info})))
    })())
}
#[tauri::command(async, rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
pub(crate) fn preview_structure_generation(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
    filename: String,
    variant: usize,
    col: usize,
    row: usize,
    overwrite: bool,
    tiles_only: bool,
    accept_review: Option<bool>,
    whole_room: Option<bool>,
    charred_stones: Option<bool>,
    repairs: Option<Vec<[usize; 3]>>,
    token: String,
) -> Value {
    let owner = Owner {
        pid: expected_pid,
        signature: expected_signature,
        world_session: expected_world_session,
    };
    result((|| {
        let mut gate = ACTION.try_lock().map_err(|_| "正在核对结构，请稍后预览")?;
        gate.creation = None;
        gate.pending = None;
        let mut p = open()?;
        let r = Request {
            file: filename,
            variant,
            col,
            row,
            overwrite,
            tiles_only,
            accept_review: !tiles_only && accept_review.unwrap_or(false),
            whole_room: whole_room.unwrap_or(false),
            charred_stones: charred_stones.unwrap_or(false),
            repairs: repairs.unwrap_or_default(),
            token,
        };
        let (_, plan) = prepare(&mut gate, &mut p, &owner, r)?;
        let key = crate::save_snapshots::unique_id();
        let reply = owner.stamp(json!({"ok":true,"summary":plan.summary,"confirmation":key}));
        gate.creation = Some(Authorization {
            owner,
            plan,
            key,
            created: Instant::now(),
        });
        Ok(reply)
    })())
}
#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_structure_generation(
    expected_pid: u32,
    expected_signature: String,
    expected_world_session: String,
    confirmation: String,
    token: String,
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
        let confirmed = Authorization::consume(&mut gate.creation, &owner, &token, &confirmation)?;
        let _entity = crate::special_entities::ENTITY_LOCK
            .try_lock()
            .map_err(|_| "正在操作其他对象，请稍后重试")?;
        let mut p = open()?;
        let (frame, plan) = prepare(&mut gate, &mut p, &owner, confirmed.request.clone())?;
        if !plan.matches(&confirmed) {
            return Err(CHANGED.into());
        }
        gate.blueprint = None;
        let mut receipt = if plan.native.is_some() {
            whole::run(&mut p, &frame, &plan, &mut gate.placed)?
        } else {
            commit::run(&mut commit::Live(&mut p), &frame, &plan, &mut gate.placed)
        };
        gate.placed.flush();
        gate.placed.report(&mut receipt);
        Ok(owner.stamp(receipt))
    })())
}
