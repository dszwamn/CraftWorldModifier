//! Read the specific Sphinx component used by Steam 27594712.
//! The game owns every animation label, including its native identifier.
//! Verify the inline representation and the complete transition table.
use super::*;
const ANIMATION_TYPE: u32 = 0xc47f50;
const LABEL_BYTES: usize = 28;
const STATE_BYTES: usize = 184;
const STATES: [(&str, &str, bool); 8] = [
    ("idle", "", true),
    ("sleep", "", true),
    ("sleep_idle", "spawn", false),
    ("spawn", "sit", false),
    ("sit", "idle", false),
    ("attack", "idle", false),
    ("die", "", false),
    ("spawn_allies", "idle", false),
];

pub(super) const WAITING: usize = 312;
pub(super) const SEARCH: usize = 616;
pub(super) const SUMMON: usize = 628;
pub(super) type Label = [u8; LABEL_BYTES];
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    pub entity: Target,
    pub object: u32,
    pub component: u32,
    pub transform: u32,
    pub table: u32,
    pub wake: Label,
    pub native_base: bool,
}
#[derive(Debug, Clone)]
pub(super) struct State {
    pub key: Key,
    pub phase: Phase,
    pub id: &'static str,
    pub hp: f32,
    pub max: f32,
    pub search: f32,
    pub summon: f32,
    pub counter: i32,
    pub wave: u32,
    pub targets: u32,
    pub reserve: u32,
    pub pending: Label,
    pub pending_animation: bool,
    pub paused: bool,
    pub center: (f32, f32),
}
fn block(m: &impl MemorySource, ptr: u32, bytes: usize) -> Result<Vec<u8>, String> {
    if !valid_pointer(ptr) || ptr % 4 != 0 || ptr.checked_add(bytes as u32).is_none() {
        return Err(INVALID.into());
    }
    m.read(ptr, bytes)
        .ok()
        .filter(|v| v.len() == bytes)
        .ok_or_else(|| INVALID.into())
}
fn exact(data: &[u8], s: &str) -> bool {
    // We never copy a heap pointer, or ask the game to free a foreign string.
    data.len() >= LABEL_BYTES
        && s.len() <= 15
        && (word(data, 0) != 0) == !s.is_empty()
        && word(data, 24) == 15
        && word(data, 20) == s.len() as u32
        && data[4..4 + s.len()] == *s.as_bytes()
        && data[4 + s.len()] == 0
}
pub(super) fn label(table: &[u8], index: usize) -> Result<Label, String> {
    table
        .get(index * STATE_BYTES..index * STATE_BYTES + LABEL_BYTES)
        .and_then(|s| s.try_into().ok())
        .ok_or_else(|| INVALID.into())
}
pub(super) fn check_table(data: &[u8]) -> Result<(), String> {
    if data.len() != STATE_BYTES * STATES.len() {
        return Err(INVALID.into());
    }
    let mut used = HashSet::new();
    for (v, (name, next, repeat)) in data.chunks_exact(STATE_BYTES).zip(STATES) {
        if !exact(v, name)
            || !exact(&v[68..], next)
            || v[64] != u8::from(repeat)
            || !used.insert(word(v, 0))
        {
            return Err(INVALID.into());
        }
        if let Some(n) = STATES.iter().position(|s| s.0 == next) {
            if word(data, n * STATE_BYTES) != word(v, 68) {
                return Err(INVALID.into());
            }
        }
    }
    Ok(())
}
fn count(b: &[u8], offset: usize, stride: u32, limit: u32) -> Option<u32> {
    let (a, z, c) = (word(b, offset), word(b, offset + 4), word(b, offset + 8));
    if [a, z, c] == [0; 3] {
        return Some(0);
    }
    let len = z.checked_sub(a)?;
    let span = c.checked_sub(a)?;
    (valid_pointer(a)
        && a % 4 == 0
        && len <= span
        && len % stride == 0
        && span % stride == 0
        && span / stride <= limit)
        .then_some(len / stride)
}
pub(super) fn read_component(
    m: &impl MemorySource,
    base: u32,
    dim: crate::MapDimensions,
    a: &encounters::Actor,
    shrine: bool,
) -> Result<State, String> {
    let (_, world, w, h, pw, ph) = dim;
    if m.read_build() != Some(STEAM_27594712)
        || a.name != S
        || matches!(a.serial, 0 | u32::MAX)
        || w < 3
        || h < 3
        || !(0..w).contains(&a.col)
        || !(0..h).contains(&a.row)
    {
        return Err(INVALID.into());
    }
    let b = block(m, a.object, 672)?;
    let transform = word(&b, 40);
    let component = word(&b, 540);
    if word(&b, 0).checked_sub(base) != Some(0xc7c7d8)
        || word(&b, 108) != world
        || b[122] != 0
        || b[124..126] != [1, 1]
        || b[166..168] != [0, 0]
        || b[536] != 1
    {
        return Err(CHANGED.into());
    }
    let tr = block(m, transform, 128)?;
    if word(&tr, 4) != a.object || word(&tr, 124) != a.serial || tr[8] > 1 {
        return Err(CHANGED.into());
    }
    let parent = word(&tr, 108) != 0;
    let pos = if parent && tr[8] == 1 { 12 } else { 28 };
    let center = (number(&tr, pos), number(&tr, pos + 4));
    if (word(&tr, pos + 8) as i32, word(&tr, pos + 12) as i32) != (a.col, a.row)
        || crate::world_objects::anchor_cell(center.0, center.1, pw / w as f32, ph / h as f32, w, h)
            != Some((a.col, a.row))
    {
        return Err(CHANGED.into());
    }
    let anim = block(m, component, 356)?;
    if word(&anim, 0).checked_sub(base) != Some(ANIMATION_TYPE)
        || word(&anim, 16) != a.object
        || word(&anim, 20) != transform
        // enabled, then awaked/started/destroyed and needRemove.
        // The intervening bytes include alignment and the component alias.
        || anim[29] != 1
        || anim[64..67] != [1, 1, 0]
        || anim[168] != 0
        || anim[353] > 1
        || count(&anim, 244, STATE_BYTES as u32, 64) != Some(8)
    {
        return Err(INVALID.into());
    }
    let table = word(&anim, 244);
    let states = block(m, table, 8 * STATE_BYTES)?;
    check_table(&states)?;
    let index = word(&anim, 308) as usize;
    let name = STATES.get(index).ok_or(INVALID)?.0;
    if !exact(&anim[280..], name) || word(&anim, 280) != word(&states, index * STATE_BYTES) {
        return Err(INVALID.into());
    }
    let pending: Label = anim[WAITING..WAITING + LABEL_BYTES].try_into().unwrap();
    let phase = Phase::parse(name).ok_or(INVALID)?;
    let (hp, max, search, summon) = (
        number(&b, 228),
        number(&b, 232),
        number(&b, SEARCH),
        number(&b, SUMMON),
    );
    let wave = word(&b, 644);
    let counter = word(&b, 640) as i32;
    if !(0.001..=1.0e7).contains(&max)
        || !(0.001..=max + 0.05).contains(&hp)
        || !(-1000.0..=3600.).contains(&search)
        || !(-1000.0..=86400.).contains(&summon)
        || !(1..=10).contains(&wave)
        || !(0..=4096).contains(&counter)
    {
        return Err(INVALID.into());
    }
    let targets = count(&b, 660, 4, 4096).ok_or(INVALID)?;
    let reserve = count(&b, 648, 24, 4096).ok_or(INVALID)?;
    let key = Key {
        entity: Target {
            serial: a.serial,
            col: a.col,
            row: a.row,
        },
        object: a.object,
        component,
        transform,
        table,
        wake: label(&states, 2)?,
        native_base: parent || shrine,
    };
    if read_u32(m, a.object.checked_add(540).ok_or(INVALID)?) != Some(component)
        || read_u32(m, transform.checked_add(124).ok_or(INVALID)?) != Some(a.serial)
        || read_u32(m, component.checked_add(308).ok_or(INVALID)?) != Some(index as u32)
    {
        return Err(CHANGED.into());
    }
    Ok(State {
        key,
        phase,
        id: name,
        hp,
        max,
        search,
        summon,
        counter,
        wave,
        targets,
        reserve,
        pending,
        pending_animation: !exact(&pending, ""),
        paused: anim[353] != 0,
        center,
    })
}
pub(super) fn locate(
    m: &impl MemorySource,
    base: u32,
    dim: crate::MapDimensions,
    entity: Target,
) -> Result<State, String> {
    let s = encounters::read(m, base, dim)?;
    if s.uncertain.contains(S) {
        return Err(INVALID.into());
    }
    let mut matches = s
        .actors
        .iter()
        .filter(|a| a.serial == entity.serial && a.name == S);
    let a = matches.next().ok_or(CHANGED)?;
    if matches.next().is_some() || (a.col, a.row) != (entity.col, entity.row) {
        return Err(CHANGED.into());
    }
    read_component(m, base, dim, a, s.base)
}

// The full encounter reader has just validated the registered actor. Repeat
// the identity, world, live flags, position, state table and animation check
// on that same instance before changing a single field.
pub(super) fn recheck(
    m: &impl MemorySource,
    base: u32,
    dim: crate::MapDimensions,
    prior: &State,
) -> Result<State, String> {
    let t = prior.key.entity;
    let a = encounters::Actor {
        name: S.into(),
        object: prior.key.object,
        serial: t.serial,
        col: t.col,
        row: t.row,
        hp: prior.hp,
    };
    let s = read_component(m, base, dim, &a, false)?;
    if s.key != prior.key || s.phase != prior.phase || s.center != prior.center {
        return Err(CHANGED.into());
    }
    Ok(s)
}
