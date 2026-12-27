//! Fixed game binding, Steam 27594712. Validation also runs in the
//! existing one-shot update queue immediately before accepting a request.
use super::source::{Source, Staged};
use super::*;

const ROOM: u32 = 0x55fae0;
const GAME_ALLOC: u32 = 0xa1e22d;
const SCRIPT_MOD: u32 = 0xe1837c;
const MISMATCH: &str = "当前游戏整座加载接口未匹配，可使用按层生成";

// The installed 1.11.016 image relocates four absolute references within
// luaWorld::putRoom. Compare the complete method including its argument
// cleanup. No prefix search, address guessing or legacy queue fallback.
fn version(p: &LiveProcess, world: u32, long: bool) -> Result<(RoomInputs, String)> {
    if p.read_only_build() != Some(STEAM_27594712) {
        return Err(MISMATCH.into());
    }
    crate::pets::check_item_update(p)?;
    let at = |rva| p.base.checked_add(rva).ok_or(MISMATCH);
    let world_slot = at(ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27594712)).world)?;
    let function = at(ROOM)?;
    let allocator = at(GAME_ALLOC)?;
    if p.read_bytes(world_slot, 4).ok().as_deref() != Some(world.to_le_bytes().as_slice()) {
        return Err(CHANGED.into());
    }
    let mut body = p.read_bytes(function, 464).map_err(|_| MISMATCH)?;
    if body.len() != 464 {
        return Err(MISMATCH.into());
    }
    for i in [0x06, 0x15, 0x87, 0x95] {
        let address = u32::from_le_bytes(body[i..i + 4].try_into().unwrap());
        let normalized = address.wrapping_sub(p.base).wrapping_add(0x400000);
        body[i..i + 4].copy_from_slice(&normalized.to_le_bytes());
    }
    let allocate = p.read_bytes(allocator, 48).map_err(|_| MISMATCH)?;
    if crate::save_snapshots::digest(&body)
        != "b10ddf2cc4bda4ba233f78d3f1361c9b5497957d49f68ccd31d178d2d3868d43"
        || crate::save_snapshots::digest(&allocate)
            != "3b44a934fe9a33710185389dabe20c300fae083ecd5f389bfe07d0c99d24b0b8"
    {
        return Err(MISMATCH.into());
    }
    let script_mod = at(SCRIPT_MOD)?;
    let (script_words, id) = super::source::script(p, script_mod)?;
    Ok((
        RoomInputs {
            world_slot,
            world,
            function,
            allocator,
            script_mod,
            script_words,
            long,
        },
        id,
    ))
}

// Reuse the same version, world, script and allocator validation for a
// catalog creature's owned name. This cannot load a room or select a file.
pub(crate) fn creature_name_scope(p: &LiveProcess, world: u32) -> Result<RoomInputs> {
    version(p, world, true)
        .map(|(scope, _)| scope)
        .map_err(|_| "本局暂时无法核对长名称，请刷新地图后重试".to_string())
}

pub(super) fn definition(
    p: &LiveProcess,
    d: MapDimensions,
    file: &str,
    bp: &Blueprint,
) -> Result<(RoomInputs, Source)> {
    if !known_file(file, &bp.digest) {
        return Err("文件不在整座加载目录中".into());
    }
    let (seal, id) = version(p, d.1, file.len() > 15)?;
    let source = Source::inspect(p, &id, file, &bp.digest)?;
    if bp.scope.as_ref().is_some_and(|s| s != &source.key()) {
        return Err(CHANGED.into());
    }
    let actor_names = bp
        .actors
        .iter()
        .filter(|a| a.id != GOLEM_KIND)
        .map(|a| a.id.as_str())
        .collect::<BTreeSet<_>>();
    if !actor_names.is_empty() {
        let items = world_objects::registered_items(p, d.1, actor_names.iter().copied())?;
        if actor_names.iter().any(|&k| !items.contains_key(k)) {
            return Err("本局未找到城堡的生物出生标记".into());
        }
    }
    Ok((seal, source))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct RoomInputs {
    pub(crate) world_slot: u32,
    pub(crate) world: u32,
    pub(crate) function: u32,
    pub(crate) allocator: u32,
    pub(crate) long: bool,
    pub(crate) script_mod: u32,
    pub(crate) script_words: [u32; 6],
}

pub(crate) struct RoomCall<'a> {
    original: &'a Frame,
    plan: &'a Placement,
    seal: RoomInputs,
    source: Source,
    staged: Staged,
}

impl<'a> RoomCall<'a> {
    pub(in crate::structure_sites::generation::whole) fn new(
        p: &mut LiveProcess,
        original: &'a Frame,
        plan: &'a Placement,
    ) -> Result<Self> {
        let d = original.owner.require(p)?;
        let bp = plan.native.as_ref().ok_or(CHANGED)?;
        let (seal, source) = definition(p, d, &plan.request.file, bp)?;
        if bp.scope.as_ref() != Some(&source.key()) {
            return Err(CHANGED.into());
        }
        let staged = source.stage(&bp.digest)?;
        let request = Self {
            original,
            plan,
            seal,
            source,
            staged,
        };
        request.recheck(p)?;
        Ok(request)
    }
    pub(super) fn finish(&mut self) -> Result<()> {
        self.staged.finish()
    }
    pub(crate) fn inputs(&self) -> RoomInputs {
        self.seal
    }
    pub(crate) fn arguments(&self) -> Result<(&str, u32, u32)> {
        let shape = self.plan.native.as_ref().ok_or(CHANGED)?;
        let file = &self.plan.request.file;
        if !known_file(file, &shape.digest) {
            return Err(CHANGED.into());
        }
        let b = self.plan.bounds;
        let top = b.row.checked_add(shape.extra_top).ok_or(CHANGED)?;
        Ok((
            file,
            u32::try_from(b.col).map_err(|_| CHANGED)?,
            u32::try_from(top).map_err(|_| CHANGED)?,
        ))
    }
    pub(crate) fn recheck(&self, p: &mut LiveProcess) -> Result<()> {
        let owner = &self.original.owner;
        editing(owner)?;
        let d = owner.require(p)?;
        let bp = self.plan.native.as_ref().ok_or(CHANGED)?;
        let (seal, source) = definition(p, d, &self.plan.request.file, bp)?;
        self.staged.check(&source, &bp.digest)?;
        if self.seal != seal || self.source != source {
            return Err(CHANGED.into());
        }
        let now = Frame::read(p, owner)?;
        current_layout(self.plan, self.original, &now)?;
        require_dry(p, d, self.plan.bounds)?;
        owner.require(p)?;
        Ok(())
    }
}
