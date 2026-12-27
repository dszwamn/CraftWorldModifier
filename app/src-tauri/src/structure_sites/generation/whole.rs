//! Fixed .map rooms passed through the game's own level loader. Nothing in
//! the UI can supply a native entry point, raw file path or custom script.
//! The layer editor remains a separate, deterministic operation.
use super::*;
use ctw_structure::{
    grid_edit::placement::Footprint, template::Template, template_objects::Marker,
};
use std::sync::OnceLock;
mod receipt;
mod runtime;
mod source;
mod stones;
pub(super) use receipt::run;
pub(crate) use runtime::{creature_name_scope, RoomCall, RoomInputs};
#[cfg(test)]
mod tests;

pub(super) const GOLEM: &str = "primal_golem_room_17.map";
const CASTLE: &str = "l1_coop_castle.map";
const OLD_CASTLE: &str = "l1_coop_castle_old.map";
const GOLEM_KIND: &str = "primal_lava_golem";
const GOLEM_TILE: &str = "primal_lava_golem_spawner";
const STONE: &str = "primal_stone_charred_03";
const CRATER: &str = "primal_crater_charred_01";

fn catalog() -> &'static BTreeMap<&'static str, &'static str> {
    static FILES: OnceLock<BTreeMap<&'static str, &'static str>> = OnceLock::new();
    FILES.get_or_init(|| {
        include_str!("whole/catalog.sha256")
            .lines()
            .filter_map(|r| r.split_once(' '))
            .collect()
    })
}
fn known_file(name: &str, digest: &str) -> bool {
    name.ends_with(".map")
        && name.len() <= 63
        && name[..name.len() - 4]
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        && catalog().get(name) == Some(&digest)
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub(super) struct Blueprint {
    digest: String,
    scope: Option<String>,
    pub actors: Vec<Marker>,
    pub optional: Vec<Marker>,
    stone_id: Option<u16>,
    pub extra_top: usize,
    pub note: String,
}

#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct Modes {
    pub whole: Option<Blueprint>,
    pub reason: Option<String>,
    pub stone: Option<u16>,
    pub stone_points: Vec<Marker>,
    pub occupied: Vec<[usize; 4]>,
}

// An optional entity is restorable only when the game actually registered
// it at one of the two original anchors. This grants no item factory access.
pub(super) fn archive_optional(
    file: &str,
    variant: usize,
    size: (usize, usize),
    id: &str,
    x: usize,
    y: usize,
) -> bool {
    file == GOLEM
        && variant == 1
        && size == (24, 12)
        && id == STONE
        && matches!((x, y), (8, 8) | (12, 8))
}

fn provided_stones(
    file: &str,
    t: &Template,
    b: &[u8],
    d: &str,
    fp: &Footprint,
    names: &BTreeMap<u16, String>,
) -> Option<(u16, Vec<Marker>)> {
    if file != GOLEM || !known_file(file, d) || fp.variant_count != 1 {
        return None;
    }
    let mut id = names
        .iter()
        .filter(|(_, n)| n.eq_ignore_ascii_case(STONE))
        .map(|(k, _)| *k);
    let stone = id.next().filter(|&v| v < 16384)?;
    if id.next().is_some() {
        return None;
    }
    let pts = t.objects(b).ok()?.fixed_markers(t)?;
    let expected = BTreeSet::from([(8usize, 8usize), (12, 8)]);
    if pts.len() != 2
        || pts.iter().map(|m| (m.col, m.row)).collect::<BTreeSet<_>>() != expected
        || pts.iter().any(|m| {
            m.id != STONE
                || !fp.cells.iter().any(|c| {
                    c.0 == m.col
                        && c.1 == m.row
                        && c.2
                            .and_then(|k| names.get(&k))
                            .is_some_and(|n| n.eq_ignore_ascii_case(CRATER))
                })
        })
    {
        return None;
    }
    Some((stone, pts))
}

fn placement(
    file: &str,
    digest: &str,
    t: &Template,
    bytes: &[u8],
    fp: &Footprint,
    report: &attachments::Report,
    problem: Option<&String>,
) -> Result<Blueprint> {
    if !known_file(file, digest) {
        return Err("模板内容与本机核对版本不一致".into());
    }
    let table = t.objects(bytes)?;
    if table.segment_count != 0 || fp.variant_count != 1 {
        return Err("游戏会自行组合分段，按层模式可保留所选组合".into());
    }
    if table.skipped != 0 || table.markers.len() > 128 {
        return Err("模板有未对齐的坐标或超量对象，请使用按层补点".into());
    }
    if file != GOLEM && problem.is_some() {
        return Err("本局物件定义不完整".into());
    }
    if fp.cells.is_empty() {
        return Err("没有可核对的模板图层".into());
    }
    if report.merged != 0 {
        return Err("同名同格的重复记录需按层合并".into());
    }
    let [left, top, right, bottom] = t.grid.bounds.map(|x| x as usize);
    let top = top.checked_sub(report.top).ok_or(CHANGED)?;
    if fp.width != right - left + 1 || fp.height != bottom - top + 1 {
        return Err("模板与已选组合的实占边界不一致".into());
    }
    let mut expected = fp.objects.markers.clone();
    let mut actors = Vec::new();
    let mut optional = Vec::new();
    for mut m in table.markers {
        if !(left..=right).contains(&m.col) || !(top..=bottom).contains(&m.row) {
            return Err("边界外还有对象，请使用按层放置".into());
        }
        m.col -= left;
        m.row -= top;
        match (file, m.id.as_str()) {
            (CASTLE | OLD_CASTLE, "dead_lord" | "zombie_solder") => actors.push(m),
            (GOLEM, STONE) => optional.push(m),
            (_, "home" | "portal" | "primal_portal" | "tf_level_portal" | "pyramid_spawner") => {
                return Err("涉及关卡核心对象，请沿用按层放置".into())
            }
            _ => {
                let i = expected
                    .iter()
                    .position(|other| other == &m)
                    .ok_or("模板有未核实的独立物件")?;
                expected.swap_remove(i);
            }
        }
    }
    if !expected.is_empty()
        || optional.len() != if file == GOLEM { 2 } else { 0 }
        || actors.len()
            != match file {
                CASTLE => 7,
                OLD_CASTLE => 5,
                _ => 0,
            }
        || report.skipped.len() != optional.len() + actors.len()
    {
        return Err("对象与模板清单未能一一对应".into());
    }
    let note = if !actors.is_empty() {
        format!("包含 1 个亡灵领主和 {} 条僵尸士兵出生标记。可能出现敌人，移除结构不会清除已出生的生物。",actors.len()-1)
    } else if file == GOLEM {
        "含魔像出生方块。两处焦黑石由游戏解释，若没有独立物件定义，游戏可能只放置坑口。".to_owned()
    } else {
        "由游戏初始化房间和附属物。开关、机关和生物事件由游戏处理。".to_owned()
    };
    Ok(Blueprint {
        digest: digest.to_owned(),
        scope: None,
        actors,
        optional,
        stone_id: None,
        extra_top: report.top,
        note,
    })
}

impl Modes {
    pub fn read(
        p: &LiveProcess,
        d: MapDimensions,
        file: &str,
        digest: &str,
        t: &Template,
        bytes: &[u8],
        fp: &Footprint,
        names: &BTreeMap<u16, String>,
        report: &attachments::Report,
        problem: Option<&String>,
    ) -> Self {
        let mut m = Self::default();
        if let Some((id, points)) = provided_stones(file, t, bytes, digest, fp, names) {
            m.stone = Some(id);
            m.stone_points = points;
        }
        let checked = placement(file, digest, t, bytes, fp, report, problem).and_then(|mut plan| {
            plan.stone_id=m.stone;
            // This is a service block with a spawn property, not an Item.
            // The game can consume the foreground when the creature appears.
            if file.starts_with("primal_golem_room_"){
                for &(col,row,front,_) in &fp.cells {
                    if front.and_then(|id|names.get(&id)).is_some_and(|v|v.eq_ignore_ascii_case(GOLEM_TILE)){
                        plan.actors.push(Marker{id:GOLEM_KIND.into(),col,row});
                    }
                }
                if file==GOLEM && (plan.actors.len()!=1||plan.actors[0].col!=17||plan.actors[0].row!=7){
                    return Err("魔像出生方块与原房间位置不一致".into());
                }
                if !plan.actors.is_empty(){
                    plan.note=if file==GOLEM{
                        "含熔岩魔像出生方块。两处焦黑石由游戏处理，可能保留坑口。移除结构不清除已出生的生物。".into()
                    }else{"含熔岩魔像出生方块，移除结构不会清除已出生的生物。".into()};
                }
            }
            let (_, source) = runtime::definition(p, d, file, &plan)?;
            plan.scope=Some(source.key());
            if source.scoped(){
                plan.note.push_str("本局使用模组目录。确认后按需临时放入同名原版房间文件，用后清理，不覆盖已有文件。");
            }
            Ok(plan)
        });
        match checked {
            Ok(available) => m.whole = Some(available),
            Err(e) => m.reason = Some(e),
        }
        m
    }
    pub fn public(&self) -> Value {
        json!({"ready":self.whole.is_some(),"reason":self.reason,
            "note":self.whole.as_ref().map(|v|&v.note),
            "actors":self.whole.as_ref().map(|v|v.actors.as_slice()).unwrap_or_default(),
            "optional":self.whole.as_ref().map(|v|v.optional.as_slice()).unwrap_or_default(),
            "stone_id":self.stone,"stone_points":self.stone_points,"occupied":self.occupied})
    }
}

pub(super) fn choose(
    layout: &Layout,
    frame: &Frame,
    b: Bounds,
    r: &Request,
) -> Result<Option<Blueprint>> {
    if !r.whole_room && !r.charred_stones {
        return Ok(None);
    }
    if !r.repairs.is_empty() || !r.accept_review || r.tiles_only {
        return Err("请选择一种生成方式，核对后再确认".into());
    }
    if r.charred_stones {
        if layout.file != GOLEM
            || layout.modes.stone.is_none()
            || layout.modes.stone_points.len() != 2
        {
            return Err("焦黑石位置与模板不一致".into());
        }
        if !r.whole_room {
            return Ok(None);
        }
    }
    let bp = layout
        .modes
        .whole
        .as_ref()
        .ok_or("本模板不能使用游戏整座加载")?;
    if r.charred_stones
        && (bp.stone_id != layout.modes.stone
            || bp.optional.len() != 2
            || bp
                .optional
                .iter()
                .any(|o| !layout.modes.stone_points.contains(o))
            || !layout.markers.is_empty())
    {
        return Err(CHANGED.into());
    }
    if r.overwrite
        || !known_file(&r.file, &bp.digest)
        || r.variant != 1
        || layout.variants != 1
        || layout.width != b.width
        || layout.height != b.height
    {
        return Err("整座模式仅可在空白位置使用原版固定布局".into());
    }
    clear_area(frame, b)?;
    if layout.blocked.iter().any(|&(x, y)| b.contains(x, y)) {
        return Err("已有记录占用整座落点，请换位置或使用按层放置".into());
    }
    Ok(Some(bp.clone()))
}

fn dry(water: &[i64], width: usize, b: Bounds) -> Result<()> {
    if width == 0
        || b.col.checked_add(b.width).is_none_or(|x| x > width)
        || b.row
            .checked_add(b.height)
            .is_none_or(|y| y > water.len() / width)
    {
        return Err(CHANGED.into());
    }
    for y in b.row..b.row + b.height {
        let start = y * width + b.col;
        // As in map_edit/area, only the low five bits represent depth.
        if let Some(dx) = water[start..start + b.width]
            .iter()
            .position(|v| v & 31 != 0)
        {
            return Err(format!(
                "({}, {y}) 有水，请改选干燥空地或按层放置",
                b.col + dx
            ));
        }
    }
    Ok(())
}
pub(super) fn require_dry(p: &mut LiveProcess, d: MapDimensions, b: Bounds) -> Result<()> {
    let layers = crate::runtime_checks::read_layers(p, p.base, d)?;
    dry(&layers.water, d.2 as usize, b)
}

pub(super) fn clear_area(frame: &Frame, b: Bounds) -> Result<()> {
    if !frame.near(b).is_empty() || frame.registrations.iter().any(|r| r.bounds.intersects(b)) {
        return Err("整座落点与已有房间或物件相交，请换位置或使用按层放置".into());
    }
    if let Some(pos) = frame.region(b)?.iter().position(|&v| v != (EMPTY, EMPTY)) {
        let (x, y) = b.point(pos);
        return Err(format!(
            "整座加载需要空白区域，({x}, {y}) 已有地形。可切回按层放置"
        ));
    }
    Ok(())
}

pub(super) fn current_layout(plan: &Placement, original: &Frame, frame: &Frame) -> Result<()> {
    if plan.native.is_none()
        || plan.request.tiles_only
        || (plan.request.charred_stones
            && (plan.request.file != GOLEM
                || plan
                    .native
                    .as_ref()
                    .is_none_or(|bp| bp.optional.len() != 2 || bp.stone_id.is_none())))
        || !plan.request.whole_room
        || !plan.request.accept_review
        || plan.request.overwrite
        || !plan.request.repairs.is_empty()
        || plan.request.variant != 1
        || original.owner != frame.owner
        || original.width != frame.width
        || original.registrations != frame.registrations
        || frame.region(plan.bounds)? != plan.before
        || frame.items(plan.bounds) != plan.old_objects
        || (plan.members.iter().any(|m| m.id == "pandora_chest")
            && frame.objects.iter().any(|o| o.id == "pandora_chest"))
    {
        return Err(CHANGED.into());
    }
    clear_area(frame, plan.bounds)
}
