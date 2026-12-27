//! Room-only fixtures. The catalog of independently placeable objects has
//! different semantics. A room grant binds a verified file digest and layout
//! to a small list of additional point/type pairs. Never take a point list
//! from the client or infer support from the presence of an Item alone.
use super::*;
use ctw_structure::{
    grid_edit::placement::Footprint, template::Template, template_objects::Marker,
};
use std::sync::OnceLock;

// Metadata only. This accelerates catalog searches and is never used for
// placement or recovery. The authoritative shape always comes from the file.
pub(crate) fn lookup(file: &str) -> Option<&'static str> {
    static TEXT: OnceLock<BTreeMap<&'static str, String>> = OnceLock::new();
    TEXT.get_or_init(|| {
        include_str!("attachment-index.txt")
            .lines()
            .filter_map(|s| {
                let (key, ids) = s.split_once(' ')?;
                let terms = ids
                    .split_whitespace()
                    .map(|id| format!("{} {}", id, world_objects::display_name(id)))
                    .collect::<Vec<_>>()
                    .join(" ");
                Some((key, terms))
            })
            .collect()
    })
    .get(file)
    .map(String::as_str)
}

pub(crate) fn group(file: &str) -> &'static str {
    if capacity(file, 1) > TOO_MANY {
        return "large";
    }
    match file {
        "ww_portal_01.map"
        | "stone_eater_room_04.map"
        | "stone_eater_room_05.map"
        | "stone_eater_room_07.map" => "repair",
        "l1_coop_castle.map" | "l1_coop_castle_old.map" => "mixed",
        "primal_golem_room_17.map" => "blocks",
        _ if grants().contains_key(format!("{file}#1").as_str()) => "reviewed",
        _ => "",
    }
}

// Limits are for the generated sparse change list only. Natural structures,
// ordinary map edits and arbitrary/non-reviewed files retain their limits.
pub(super) fn capacity(file: &str, variant: usize) -> usize {
    if variant != 1 {
        return TOO_MANY;
    }
    match file {
        "evil_dark1_226x20_01.map" => 4274,
        "evil_dark2_225x20_01.map" => 4200,
        "frt_light1_205x30_01.map" => 5157,
        "frt_light1_205x30_02.map" => 5467,
        "frt_light1_220x20_01.map" => 6404,
        "mountain.map" => 4649,
        "schema_ww.map" => 12582,
        _ => TOO_MANY,
    }
}

pub(super) fn saved_capacity(file: &str, variant: usize, size: (usize, usize)) -> usize {
    if grants()
        .get(format!("{file}#{variant}").as_str())
        .is_some_and(|g| g.size == size)
    {
        capacity(file, variant)
    } else {
        TOO_MANY
    }
}

#[derive(Debug)]
struct Grant {
    digest: &'static str,
    size: (usize, usize),
    extras: BTreeSet<(&'static str, usize, usize)>,
}

// One line per reviewed variant. The installed-catalog test compares these
// declarations to the game files and current item names without placing them.
fn grants() -> &'static BTreeMap<&'static str, Grant> {
    static TABLE: OnceLock<BTreeMap<&'static str, Grant>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("reviewed-layouts.txt")
            .lines()
            .filter_map(|line| {
                let mut words = line.split_whitespace();
                let key = words.next()?;
                let digest = words.next()?;
                let size = (words.next()?.parse().ok()?, words.next()?.parse().ok()?);
                let mut extras = BTreeSet::new();
                let values = words.next()?;
                if values != "-" {
                    for s in values.split(',') {
                        let mut point = s.split(':');
                        let id = point.next()?;
                        let x = point.next()?.parse().ok()?;
                        let y = point.next()?.parse().ok()?;
                        if !extended(id)
                            || x >= size.0
                            || y >= size.1
                            || point.next().is_some()
                            || !extras.insert((id, x, y))
                        {
                            return None;
                        }
                    }
                }
                (words.next().is_none() && digest.len() == 64).then_some((
                    key,
                    Grant {
                        digest,
                        size,
                        extras,
                    },
                ))
            })
            .collect()
    })
}

// Items with spawn="..." are creature editor marks, not room Item instances.
// primal_stone_charred_03 is a block/resource, absent from the Item registry.
// Neither category can be passed to the item factory.
fn effect(id: &str) -> Option<&'static str> {
    Some(match id {
        "passage_f" | "hive" | "dark_elfs_portal" => "可能生成生物",
        "gate_main"
        | "gate_jormund"
        | "greate_portal"
        | "dwarf_fortress_door_portal"
        | "dwarf_kind_portal"
        | "tf_level_portal" => "含功能传送门，不自动配对或激活",
        "service_marker_elf_post"
        | "service_marker_dwarf_post"
        | "dark_elfs_goal"
        | "dwarf_goal"
        | "temples"
        | "chest_lev1_coop" => "涉及关卡或任务条件",
        "pandora_chest" => "可能触发潘多拉事件",
        "additional_warehouse_hl" => "可能改变仓库关联",
        "trolley" | "trolley_switch" | "elevator_dwarf" | "locomotive_dwarf" => {
            "含运输设施，位置可能变化"
        }
        "shooter_tower_gnomes" | "dwarf_cannon_big" | "pirate_ship" => "含自动战斗设施",
        "shop_dwarf_01" | "shop_dwarf_03" => "商店交互依赖关卡",
        _ => return None,
    })
}
pub(super) fn extended(id: &str) -> bool {
    effect(id).is_some()
        || matches!(
            id,
            "main_bridge_l"
                | "main_bridge_r"
                | "fishborn_temple"
                | "factory_dark_elfs_01"
                | "factory_dark_elfs_02"
                | "factory_dark_elfs_03"
                | "factory_dark_elfs_04"
                | "buildings_outside_01"
                | "buildings_outside_02"
                | "buildings_outside_03"
                | "buildings_outside_04"
                | "buildings_outside_05"
                | "pennants_01"
                | "pennants_02"
                | "pennants_column_02"
                | "throne_dwarf_tf"
                | "treasury_arch_01"
        )
}

pub(super) fn allowed(
    file: &str,
    n: usize,
    size: (usize, usize),
    id: &str,
    x: usize,
    y: usize,
) -> bool {
    layout::declared_fixture(id)
        || grants()
            .get(format!("{file}#{n}").as_str())
            .is_some_and(|g| g.size == size && g.extras.contains(&(id, x, y)))
}

// These pairs occupy one anchor in the original files. Only a sibling
// created and verified earlier in this exact transaction can share the cell.
pub(super) fn paired(file: &str, a: &str, b: &str) -> bool {
    let (a, b) = if a < b { (a, b) } else { (b, a) };
    matches!(
        (file, a, b),
        (
            "frt_light1_130x20_01.map",
            "scaffolding_iron_hl",
            "side_staircase_l"
        ) | (
            "stone_eater_room_18.map",
            "stone_eater_cave2",
            "stone_eater_cave5"
        ) | ("l1_coop_castle.map", "chest_lev1_coop", "wall_hole")
    )
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct Repair {
    pub record: usize,
    pub index: usize,
    pub id: String,
    pub name: String,
    pub column: Option<usize>,
}

// Repair only records whose type is known but whose template position
// is unusable. The UI selects a record number and a supported local point.
// It cannot supply an object ID, fabricate an extra copy, or change a layer.
pub(super) fn placements(layout: &Layout, r: &Request) -> Result<Vec<Marker>> {
    let report = &layout.report;
    if r.repairs.is_empty() {
        return Ok(vec![]);
    }
    if r.tiles_only
        || !r.accept_review
        || !report.reviewed
        || r.repairs.len() > report.repairable.len()
        || r.repairs.len() > layout.issues
    {
        return Err("附属物补点与当前组合不符".into());
    }
    let mut seen = BTreeSet::new();
    let mut result = vec![];
    let mut taken: BTreeSet<_> = layout.markers.iter().map(|m| [m.col, m.row]).collect();
    for &[record, col, row] in &r.repairs {
        let option = report
            .repairable
            .iter()
            .find(|m| m.record == record)
            .ok_or("补点记录不在当前模板中")?;
        if !seen.insert(record)
            || !taken.insert([col, row])
            || !report.support.contains(&[col, row])
            || col >= layout.width
            || row >= layout.height
            || !can_move(&layout.file, &option.id)
            || !layout
                .cells
                .iter()
                .any(|c| c.0 == col && c.1 == row + 1 && c.2.is_some())
            || layout
                .cells
                .iter()
                .any(|c| c.0 == col && c.1 == row && c.2.is_some())
        {
            return Err("只能为缺失记录选择模板中有支撑且未占用的空前景格".into());
        }
        result.push(Marker {
            id: option.id.clone(),
            col,
            row,
        });
    }
    Ok(result)
}
fn can_move(file: &str, id: &str) -> bool {
    match file {
        "ww_portal_01.map" => id == "scroll_chest",
        "stone_eater_room_04.map" | "stone_eater_room_05.map" | "stone_eater_room_07.map" => {
            matches!(
                id,
                "stone_eater_cave1" | "stone_eater_cave2" | "stone_eater_cave4"
            )
        }
        _ => false,
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub(super) struct Report {
    pub reviewed: bool,
    pub top: usize,
    pub paired: usize,
    pub shared: usize,
    pub merged: usize,
    pub repairable: Vec<Repair>,
    pub support: Vec<[usize; 2]>,
    pub skipped: Vec<String>,
    pub effects: BTreeSet<&'static str>,
}
impl Report {
    pub fn needs_review(&self) -> bool {
        !self.effects.is_empty() || self.merged > 0 || !self.skipped.is_empty()
    }
    pub fn notes(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.top > 0 {
            lines.push("已包含方块上方一格的附属物".into());
        }
        if self.shared > 0 {
            lines.push(format!("{} 个附属点保留模板前景", self.shared));
        }
        if self.paired > 0 {
            lines.push(format!("{} 处原有同格组合", self.paired));
        }
        if self.merged > 0 {
            lines.push(format!("{} 条重复门记录按同名同格合并", self.merged));
        }
        lines.extend(self.effects.iter().map(|s| (*s).to_owned()));
        lines
    }
}
fn invalid_reason(id: &str) -> &'static str {
    match id {
        "zombie_solder" | "dead_lord" => "生物出生标记，不是独立物件",
        "primal_stone_charred_03" => "只有方块定义，本局没有同名独立物件",
        _ => "没有核实此模板附属物",
    }
}

// Only extend the normalized layout for the *observed* row directly
// above a fixed, unsegmented room. The selected origin includes that row.
// Never clamp a bad marker or change a saved natural room's bounds.
fn top_edge(t: &Template, fp: &mut Footprint, g: &Grant) -> Result<usize> {
    let mut edge = vec![];
    for issue in fp.objects.issues.iter().filter(|i| i.reason == "outside") {
        let [Some(x), Some(y)] = issue.pixels else {
            return Err(CHANGED.into());
        };
        let [left, top, _, _] = t.grid.bounds;
        if fp.variant_count != 1
            || top == 0
            || y != (top * 60 - 30) as f32
            || !x.is_finite()
            || x % 60. != 30.
            || x < (60 * left + 30) as f32
            || x >= (60 * t.grid.width) as f32
            || !matches!(
                issue.id.as_str(),
                "main_bridge_l" | "main_bridge_r" | "fishborn_temple"
            )
        {
            return Err("模板边缘的附属点无法核实".into());
        }
        let col = (x / 60.) as usize - left as usize;
        if col >= fp.width || !g.extras.contains(&(issue.id.as_str(), col, 0)) {
            return Err(CHANGED.into());
        }
        edge.push(Marker {
            id: issue.id.clone(),
            col,
            row: 0,
        });
    }
    let shift = usize::from(!edge.is_empty());
    if g.size != (fp.width, fp.height + shift) {
        return Err(CHANGED.into());
    }
    if shift > 0 {
        fp.height += 1;
        for c in &mut fp.cells {
            c.1 += 1;
        }
        for m in &mut fp.objects.markers {
            m.row += 1;
        }
        fp.objects.markers.extend(edge);
    }
    Ok(shift)
}

pub(super) fn project(
    file: &str,
    n: usize,
    digest: &str,
    t: &Template,
    fp: &mut Footprint,
) -> Result<Report> {
    let Some(g) = grants()
        .get(format!("{file}#{n}").as_str())
        .filter(|g| g.digest == digest)
    else {
        // Unreviewed files retain the strict rules. A matching size alone
        // does not authorize a shared foreground or a functional object.
        layout::attachment_kinds(&fp.objects, &fp.cells)?;
        return Ok(Report::default());
    };
    if fp.objects.markers.len() + fp.objects.issues.len() > 128 {
        return Err("模板附属记录超过 128 条".into());
    }
    let mut audit = Report {
        reviewed: true,
        top: top_edge(t, fp, g)?,
        ..Report::default()
    };
    let mut doors = BTreeMap::new();
    for r in &fp.objects.issues {
        match (r.reason, file, r.id.as_str(), r.relative) {
            ("outside", _, _, _) if audit.top > 0 => {}
            // This file contains two entries for each door. One AABB is
            // local to (0,0), the other is in room space. The decoded centres
            // agree. Emit a single new Item per door, never copy either serial.
            ("duplicate", "aliens_room_2.map", "alien_door", Some([x, y])) => {
                *doors.entry((x, y)).or_insert(0) += 1
            }
            ("invalid", _, _, _) => {
                if can_move(file, &r.id) {
                    let left = t.grid.bounds[0] as usize;
                    let column = r.pixels[0]
                        .filter(|&v| v >= 30. && v % 60. == 30.)
                        .and_then(|v| ((v / 60.) as usize).checked_sub(left))
                        .filter(|&x| x < fp.width && fp.variant_count == 1);
                    audit.repairable.push(Repair {
                        record: r.record,
                        index: audit.skipped.len(),
                        id: r.id.clone(),
                        name: world_objects::display_name(&r.id),
                        column,
                    });
                }
                audit.skipped.push(format!(
                    "第 {} 条 {} 的坐标不在模板内",
                    r.record,
                    world_objects::display_name(&r.id)
                ));
            }
            ("duplicate", _, "zombie_solder", _) => audit.skipped.push(format!(
                "第 {} 条 {} 为生物出生标记",
                r.record,
                world_objects::display_name(&r.id)
            )),
            _ => return Err("模板对象记录与核对清单不一致".into()),
        }
    }
    for ((col, row), count) in doors {
        if count != 2 || col >= fp.width || row >= fp.height {
            return Err(CHANGED.into());
        }
        fp.objects.markers.push(Marker {
            id: "alien_door".into(),
            col,
            row,
        });
        audit.merged += 1;
    }
    let mut seen = BTreeMap::<(usize, usize), Vec<String>>::new();
    let mut found = BTreeSet::new();
    let mut markers = vec![];
    for m in &fp.objects.markers {
        let point = (m.col, m.row);
        if m.col >= fp.width || m.row >= fp.height {
            return Err(CHANGED.into());
        }
        if g.extras.contains(&(m.id.as_str(), m.col, m.row)) {
            found.insert((m.id.as_str(), m.col, m.row));
        } else if !layout::declared_fixture(&m.id) {
            audit.skipped.push(format!(
                "({}, {}) {} · {}",
                m.col,
                m.row,
                world_objects::display_name(&m.id),
                invalid_reason(&m.id)
            ));
            continue;
        }
        let peers = seen.entry(point).or_default();
        if let Some(first) = peers.first() {
            if peers.len() != 1 || !paired(file, first, &m.id) {
                return Err(CHANGED.into());
            }
            audit.paired += 1;
        }
        peers.push(m.id.clone());
        if fp
            .cells
            .iter()
            .any(|c| (c.0, c.1) == point && c.2.is_some())
        {
            audit.shared += 1;
        }
        markers.push(m.clone());
    }
    if found != g.extras {
        return Err("模板内功能附属物的名称或位置与核对清单不符".into());
    }
    if !audit.repairable.is_empty() {
        let mut filled: BTreeSet<_> = markers.iter().map(|m| (m.col, m.row)).collect();
        let mut inner = BTreeSet::new();
        for &(x, y, f, b) in &fp.cells {
            if f.is_some() {
                filled.insert((x, y));
            }
            if b.is_some() {
                inner.insert((x, y));
            }
        }
        for &(x, y, f, _) in &fp.cells {
            if y > 0 && f.is_some() && !filled.contains(&(x, y - 1)) {
                audit.support.push([x, y - 1]);
            }
        }
        audit.support.sort_by_key(|&[x, y]| {
            (
                !inner.contains(&(x, y)),
                x.abs_diff(fp.width / 2) + y.abs_diff(fp.height / 2),
                y,
                x,
            )
        });
        if audit.support.is_empty() {
            audit.repairable.clear();
        }
    }
    fp.objects.markers = markers;
    Ok(audit)
}

// Called after one consistent read of this world's definitions. If a DLC
// item is missing or duplicated, keep other independent points visible.
pub(super) fn registered(
    report: &mut Report,
    markers: &mut Vec<Marker>,
    available: &BTreeMap<String, Option<u32>>,
) -> Result<()> {
    if !report.reviewed {
        if let Some(m) = markers
            .iter()
            .find(|m| !matches!(available.get(&m.id), Some(Some(_))))
        {
            return Err(format!("本局未找到名称完全匹配的附属对象定义 {}", m.id));
        }
        return Ok(());
    }
    report
        .repairable
        .retain(|m| matches!(available.get(&m.id), Some(Some(_))));
    if report.repairable.is_empty() {
        report.support.clear();
    }
    markers.retain(|m| {
        if !matches!(available.get(&m.id), Some(Some(_))) {
            report.skipped.push(format!(
                "({}, {}) {} · 本局定义缺失或不唯一",
                m.col, m.row, m.id
            ));
            return false;
        }
        if let Some(reason) = effect(&m.id) {
            report.effects.insert(reason);
        }
        true
    });
    if markers.is_empty() && !report.skipped.is_empty() {
        return Err("没有可独立生成的附属物，可选择仅生成方块".into());
    }
    Ok(())
}
