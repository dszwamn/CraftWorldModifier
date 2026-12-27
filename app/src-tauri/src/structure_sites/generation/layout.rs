//! The UI selects a catalog file, a one-based assembly and an origin.
//! Both preview and commit re-derive every writable word here.
use super::*;
use ctw_structure::{
    grid_edit::placement::{footprint, MarkerIssue, ReferenceMarkers},
    template_objects::Marker,
};

#[derive(Clone, Debug)]
pub(super) struct Layout {
    pub file: String,
    pub name: String,
    pub variant: usize,
    pub variants: usize,
    pub width: usize,
    pub height: usize,
    pub cells: Vec<(usize, usize, Option<u16>, Option<u16>)>,
    pub markers: Vec<Marker>,
    pub blocked: BTreeSet<(usize, usize)>,
    pub token: String,
    pub issues: usize,
    pub layer_error: Option<String>,
    pub object_error: Option<String>,
    pub report: attachments::Report,
    pub modes: whole::Modes,
}
pub(super) fn declared_fixture(id: &str) -> bool {
    plan::fixture(id)
        || matches!(
            id,
            "scroll_chest"
                | "dragon_egg"
                | "scaffolding_iron_hl"
                | "big_carpenter_hl"
                | "big_forge_hl"
                | "big_kitchen_hl"
                | "big_laboratory_hl"
                | "big_workshop_hl"
                | "alien_reactor"
                | "alien_base"
                // items_11.xml and blocks_11.xml define an Alien Construction
                // with the same building damage component as warning_light.
                | "alien_caterpillar"
                // Highland furniture in items_3.xml / craft_resources_3.xml.
                | "large_crystal_of_the_main_hall"
                | "cave_orcs_hatch_01"
                | "cave_orcs_hatch_02"
                | "cave_orcs_hatch_03"
                | "cave_orcs_totem"
                | "charging_station"
                | "dark_elfs_bottle_09"
                | "dark_elfs_cage"
                | "dark_elfs_cage_02"
                | "dark_elfs_factory_lamp"
                | "dark_elfs_smithy"
                | "dark_elfs_control_pad"
                | "dark_elfs_conveyors"
                | "dark_elfs_altar"
                | "drilling_machine_01"
                | "drilling_machine_02"
                // Item names in Wonderwood, Highland and Two Fortresses
                // have edition-specific capitals, preserved by marker_name.
                | "drilling_machine_02_l"
                | "dark_elfs_staircase_l"
                | "dark_elfs_staircase_r"
                | "side_staircase_l"
                | "side_staircase_r"
                | "vip_staircase_l"
                | "vip_staircase_r"
                | "fishborn_statue_01"
                | "statue_dwarf_tf_l"
                | "sign_shop"
                | "warning_light"
                | "wood_hidden_hole"
                | "tower_blocker"
                | "wall_hole"
                | "royal_throne_dwarves"
                | "station_dwarf"
                | "shop_dwarf_broken_01"
                | "shop_dwarf_broken_02"
                | "shop_dwarf_broken_03"
                | "statue_dwarf_tf_broken"
                // Additional scenery matched to items.xml and the DLC tables.
                // Triggers, wandering actors and paired portals are not decorations.
                | "hidden_hole"
                | "cave_orcs_camp"
                | "composition_elfs_01"
                | "dark_elfs_catapult"
                | "fishborn_barracks"
                | "fishborn_barracks_bottom"
                | "fishborn_barracks_room"
                | "fishborn_barracks_temple"
                | "fishborn_caviar_factory"
                | "fishborn_ritual_bowl"
                | "knight_throne"
                | "kitchen_hl"
                | "loading_crane_01"
                | "loading_crane_02"
                | "long_banner"
                | "main_gate_hl"
                | "main_gnome_statue_01"
                | "main_gnome_statue_02"
                | "main_gnome_statue_01_broken"
                | "main_gnome_statue_02_broken"
                | "meat_suspended"
                | "meat_suspended_block"
                | "melting_plant_01"
                | "melting_plant_02"
                | "mine_arch_01"
                | "mine_arch_02"
                | "pennants_03"
                | "pennants_04"
                | "pennants_column_01"
                | "pipeline_beholder"
                | "pipeline_big_zombie"
                | "pipline_skeleton"
                | "tractor_bucket_01"
        )
}

fn resolve_anchors(
    p: &LiveProcess,
    d: MapDimensions,
    file: &str,
    variant: usize,
    digest: &str,
    tpl: &ctw_structure::template::Template,
    fp: &mut ctw_structure::grid_edit::placement::Footprint,
    report: &mut attachments::Report,
) -> Result<()> {
    *report = attachments::project(file, variant, digest, tpl, fp)?;
    let available = if fp.objects.markers.is_empty() {
        BTreeMap::new()
    } else {
        crate::special_entities::placement_ready(p)?;
        world_objects::catalog_items(
            p,
            d.1,
            fp.objects
                .markers
                .iter()
                .map(|m| m.id.as_str())
                .chain(report.repairable.iter().map(|m| m.id.as_str())),
        )?
    };
    attachments::registered(report, &mut fp.objects.markers, &available)
}

#[derive(Debug)]
pub(super) enum AttachmentProblem<'a> {
    Record(&'a MarkerIssue),
    Limit(usize),
    SameCell(&'a Marker),
    Foreground(&'a Marker),
    Undeclared(&'a Marker),
}

// Preview stops at the first blocker. The catalog audit consumes the same
// checks to the end, including additional causes on an already rejected cell.
pub(super) fn attachment_problems<'a>(
    objects: &'a ReferenceMarkers,
    cells: &'a [(usize, usize, Option<u16>, Option<u16>)],
) -> impl Iterator<Item = AttachmentProblem<'a>> + 'a {
    use AttachmentProblem::*;
    let mut spots = BTreeSet::new();
    let count = objects.markers.len();
    objects
        .issues
        .iter()
        .map(Record)
        .chain((count > 128).then_some(Limit(count)))
        .chain(objects.markers.iter().flat_map(move |m| {
            let occupied = cells
                .iter()
                .any(|c| c.0 == m.col && c.1 == m.row && c.2.is_some());
            [
                (!spots.insert((m.col, m.row))).then_some(SameCell(m)),
                occupied.then_some(Foreground(m)),
                (!declared_fixture(&m.id)).then_some(Undeclared(m)),
            ]
            .into_iter()
            .flatten()
        }))
}

pub(super) fn attachment_kinds<'a>(
    objects: &'a ReferenceMarkers,
    cells: &[(usize, usize, Option<u16>, Option<u16>)],
) -> Result<BTreeSet<&'a String>> {
    use AttachmentProblem::*;
    if let Some(problem) = attachment_problems(objects, cells).next() {
        let at = |m: &Marker| format!("模板格 ({}, {}) 的 {}", m.col, m.row, m.id);
        return Err(match problem {
            Record(issue) => {
                let reason = match issue.reason {
                    "invalid" => "坐标无效或未对准格心",
                    "outside" => "超出所选布局范围",
                    "duplicate" => "在同一格重复登记",
                    _ => "记录异常",
                };
                format!("模板第 {} 条对象记录 {} {reason}", issue.record, issue.id)
            }
            Limit(count) => format!("当前组合有 {count} 个附属对象，超过 128 个上限"),
            SameCell(m) => format!("{} 与其他附属对象同格", at(m)),
            Foreground(m) => format!("{} 与模板前景重叠", at(m)),
            Undeclared(m) => {
                // Explain common rejections only. No catalog entry or display
                // alias can grant the permission checked by declared_fixture.
                let reason = match m.id.as_str() {
                    "home" | "home_add" | "additional_warehouse_hl" => "关联仓库，不随结构放置",
                    "passage_f" | "hive" | "dead_lord" | "zombie_solder" => {
                        "会生成生物，不能随结构放置"
                    }
                    "greate_portal"
                    | "gate_main"
                    | "gate_jormund"
                    | "dark_elfs_portal"
                    | "dwarf_kind_portal"
                    | "dwarf_fortress_door_portal"
                    | "tf_level_portal" => "是功能传送门，不能随结构放置",
                    _ => "尚未核实为结构附属物",
                };
                format!("{} {reason}", at(m))
            }
        });
    }
    Ok(objects.markers.iter().map(|m| &m.id).collect())
}

impl Layout {
    pub fn read(
        p: &mut LiveProcess,
        frame: &Frame,
        history: &History,
        filename: &str,
        variant: usize,
    ) -> Result<Self> {
        let d = frame.owner.require(p)?;
        let file = filename;
        let catalog = crate::get_structure_catalog();
        let entry = catalog["rows"]
            .as_array()
            .and_then(|list| {
                list.iter()
                    .find(|row| row["file"] == file && row["header_ok"] == true)
            })
            .ok_or("找不到所选模板，请刷新目录")?;
        let root = std::path::PathBuf::from(p.image_path().ok_or("游戏目录不可用")?);
        let levels = root.parent().ok_or("无法定位当前游戏目录")?.join("Levels");
        let (tpl, bytes) = crate::room_templates::checked_file(&levels, entry)
            .ok_or("本机模板与目录不符，请检查游戏文件")?;
        let names = crate::map_edit::structure_names(p, d.1)?;
        let (mut fp, mut layer_error) = match footprint(&tpl, &bytes, variant, &names) {
            Ok(shape) => (shape, None),
            Err(e) => {
                // The file dictionary is permitted for displaying a silhouette only.
                // A non-resolved layout can never become a generation plan.
                (footprint(&tpl, &bytes, variant, &tpl.names)?, Some(e))
            }
        };
        let digest = crate::save_snapshots::digest(&bytes);
        let mut report = attachments::Report::default();
        let object_error =
            resolve_anchors(p, d, file, variant, &digest, &tpl, &mut fp, &mut report).err();
        let issues = if report.reviewed {
            report.skipped.len()
        } else {
            fp.objects.issues.len()
        };
        if fp.width > d.2 as usize || fp.height > d.3 as usize {
            layer_error = Some(format!(
                "组合为 {} × {}，超过当前地图尺寸",
                fp.width, fp.height
            ));
        }
        let mut modes = if layer_error.is_none() {
            whole::Modes::read(
                p,
                d,
                file,
                &digest,
                &tpl,
                &bytes,
                &fp,
                &names,
                &report,
                object_error.as_ref(),
            )
        } else {
            whole::Modes::default()
        };
        if modes.whole.is_some() {
            let max_row = frame.tiles.len() / frame.width;
            modes.occupied = frame
                .registrations
                .iter()
                .map(|r| r.bounds)
                .chain(frame.objects.iter().map(|o| o.protection(frame.unit)))
                .filter(|b| b.col < frame.width && b.row < max_row)
                .map(|b| {
                    [
                        b.col,
                        b.row,
                        b.width.min(frame.width - b.col),
                        b.height.min(max_row - b.row),
                    ]
                })
                .filter(|v| v[2] > 0 && v[3] > 0)
                .collect();
        }
        let mut blocked = history.occupied(frame);
        // Removal protects the full footprint of nearby independent items.
        // Apply that same exclusion *before* generating any layer, including
        // items whose centre is just outside the selected rectangle.
        for o in &frame.objects {
            let p = o.protection(frame.unit);
            for y in p.row..(p.row + p.height).min(frame.tiles.len() / frame.width) {
                for x in p.col..(p.col + p.width).min(frame.width) {
                    blocked.insert((x, y));
                }
            }
        }
        // Only actual occupied layers of a matching room are protected.
        // Never use the full UnderRoom bounding rectangle as a collision map.
        if !frame.registrations.is_empty() {
            let lib = models::Library::load(
                &levels,
                catalog["rows"].as_array().ok_or(CHANGED)?,
                &frame.registrations,
                &names,
            );
            for r in &frame.registrations {
                if let Ok(model) = lib.identify(frame, r) {
                    blocked.extend(
                        model
                            .cells
                            .iter()
                            .map(|(x, y, _)| (r.bounds.col + x, r.bounds.row + y)),
                    );
                }
            }
        }
        let token = hash(&(
            &frame.owner,
            file,
            variant,
            &digest,
            &fp.cells,
            &fp.objects.markers,
            fp.width,
            fp.height,
            (issues, &report, &modes.whole, &modes.stone),
            layer_error.is_some(),
            object_error.is_some(),
        ))?;
        frame.owner.require(p)?;
        Ok(Self {
            file: file.into(),
            name: entry["name"].as_str().unwrap_or(file).into(),
            variant,
            variants: fp.variant_count,
            width: fp.width,
            height: fp.height,
            cells: fp.cells,
            markers: fp.objects.markers,
            blocked,
            token,
            issues,
            layer_error,
            object_error,
            report,
            modes,
        })
    }
    fn reviewed_front(&self, m: &Marker) -> Option<u16> {
        if !self.report.reviewed {
            return None;
        }
        self.cells
            .iter()
            .find(|c| (c.0, c.1) == (m.col, m.row))
            .and_then(|c| c.2)
    }
    pub fn public(&self) -> Value {
        let objects = self
            .markers
            .iter()
            .map(|m| {
                let front = self.reviewed_front(m);
                json!({"col":m.col,"row":m.row,"id":m.id,"template_front":front,
            "name":world_objects::display_name(&m.id)})
            })
            .collect::<Vec<_>>();
        let warning = (self.object_error.is_none()
            && self.markers.iter().any(|m| m.id == "fishborn_statue_01"))
        .then(|| "含鱼人雕像，完整放置后可能限制附近施法。可选仅生成方块。".to_owned());
        let note = self
            .layer_error
            .iter()
            .chain(self.object_error.iter())
            .chain(warning.iter())
            .cloned()
            .collect::<Vec<_>>()
            .join(" · ");
        json!({"name":self.name,"file":self.file,"token":self.token,"width":self.width,"height":self.height,
            "variant":self.variant,"variant_count":self.variants,"cells":self.cells,"objects":objects,
            "ready":self.layer_error.is_none(),"objects_ready":self.object_error.is_none() && self.issues==0,
            "partial_ready":self.object_error.is_none() && self.issues>0 && !self.markers.is_empty(),
            "requires_review":self.object_error.is_none() && self.report.needs_review(),
            "attachment_notes":self.report.notes(),"skipped":self.report.skipped,
            "room_modes":self.modes.public(),
            "repairable":self.report.repairable,"support_points":self.report.support,
            "merged":self.report.merged,"unresolved":self.issues,"note":note,"blocked":self.blocked})
    }
}
#[derive(Clone, Debug)]
pub(super) struct Request {
    pub file: String,
    pub variant: usize,
    pub col: usize,
    pub row: usize,
    pub overwrite: bool,
    pub tiles_only: bool,
    pub accept_review: bool,
    pub whole_room: bool,
    pub charred_stones: bool,
    pub repairs: Vec<[usize; 3]>,
    pub token: String,
}
#[derive(Clone, Debug)]
pub(super) struct Placement {
    pub request: Request,
    pub name: String,
    pub bounds: Bounds,
    pub before: Vec<Tile>,
    pub after: Vec<Tile>,
    pub old_objects: Vec<Object>,
    pub stamps: Vec<Stamp>,
    pub members: Vec<Fixture>,
    pub summary: Value,
    pub native: Option<whole::Blueprint>,
}
impl Placement {
    pub fn plan(frame: &Frame, layout: &Layout, r: Request) -> Result<Self> {
        if r.file != layout.file
            || r.variant != layout.variant
            || r.token != layout.token
            || r.token.is_empty()
        {
            return Err("模板、组合或本局已变化，请重新选择".into());
        }
        if let Some(e) = &layout.layer_error {
            return Err(e.clone());
        }
        if !r.tiles_only && !r.whole_room && !r.charred_stones {
            if let Some(e) = &layout.object_error {
                return Err(format!("{e}，可选择仅生成方块"));
            }
            if layout.issues != layout.report.skipped.len()
                || (layout.issues > 0 && layout.markers.is_empty())
            {
                return Err("附属物清单不完整，请核对预览".into());
            }
            if layout.report.needs_review() && !r.accept_review {
                return Err("请先确认功能附属物及跳过的记录，或选择仅生成方块".into());
            }
        }
        let repaired = attachments::placements(layout, &r)?;
        let b = Bounds {
            col: r.col,
            row: r.row,
            width: layout.width,
            height: layout.height,
        };
        if b.width == 0
            || b.height == 0
            || frame.width == 0
            || b.col.checked_add(b.width).is_none_or(|x| x > frame.width)
            || b.row
                .checked_add(b.height)
                .is_none_or(|y| y > frame.tiles.len() / frame.width)
        {
            return Err("结构超出地图边界，请重新选点".into());
        }
        let native = whole::choose(layout, frame, b, &r)?;
        let before = frame.region(b)?;
        let mut after = before.clone();
        let old_objects = frame.items(b);
        let protected = frame
            .near(b)
            .iter()
            .map(|o| o.protection(frame.unit))
            .collect::<Vec<_>>();
        let mut stamps = vec![];
        let mut members = vec![];
        let mut overwritten = 0usize;
        let mut layers = 0usize;
        let mut seen = BTreeSet::new();
        let index = |dx: usize, dy: usize| -> Result<(usize, usize, usize)> {
            if dx >= b.width || dy >= b.height {
                return Err("模板坐标越界".into());
            }
            let (x, y) = (b.col + dx, b.row + dy);
            if layout.blocked.contains(&(x, y)) || protected.iter().any(|area| area.contains(x, y))
            {
                return Err(format!("({x}, {y}) 与已登记对象或结构重叠，请重新选点"));
            }
            Ok((x, y, dy * b.width + dx))
        };
        for &(dx, dy, front, inner) in &layout.cells {
            let front = if r.charred_stones
                && !r.whole_room
                && layout
                    .modes
                    .stone_points
                    .iter()
                    .any(|m| (m.col, m.row) == (dx, dy))
            {
                Some(layout.modes.stone.ok_or(CHANGED)?)
            } else {
                front
            };
            let (x, y, k) = index(dx, dy)?;
            if !seen.insert(k) || (front.is_none() && inner.is_none()) {
                return Err("模板存在重复格或空格记录".into());
            }
            let (f, i) = before[k];
            let original = [f, i];
            let mut next = original;
            for (side, target) in [front, inner].into_iter().enumerate() {
                let Some(id) = target else {
                    continue;
                };
                if id >= 16384 {
                    return Err("模板材质未核实".into());
                }
                if next[side] == id {
                    continue;
                }
                if next[side] != EMPTY {
                    if !r.overwrite {
                        return Err(format!("({x}, {y}) 存在地形冲突，请重新选点或允许覆盖"));
                    }
                    overwritten += 1;
                }
                next[side] = id;
                layers += 1;
            }
            if next != original {
                after[k] = (next[0], next[1]);
                stamps.push(Stamp {
                    col: x as i32,
                    row: y as i32,
                    before: original,
                    after: next,
                });
            }
        }
        let max_changes = if layout.report.reviewed {
            attachments::saved_capacity(&layout.file, layout.variant, b.shape())
        } else {
            TOO_MANY
        };
        if stamps.len() > max_changes {
            return Err(format!(
                "本次将改动 {} 格，本模板最多可改动 {max_changes} 格",
                stamps.len()
            ));
        }
        if !r.tiles_only && !r.charred_stones {
            if layout.markers.len() + repaired.len() > 128 {
                return Err("结构附属物过多".into());
            }
            let mut anchors = BTreeMap::new();
            for m in layout.markers.iter().chain(&repaired) {
                let (x, y, k) = index(m.col, m.row)?;
                let id = m.id.as_str();
                let explicit = layout.report.reviewed
                    && attachments::allowed(
                        &layout.file,
                        layout.variant,
                        b.shape(),
                        id,
                        m.col,
                        m.row,
                    );
                if !layout::declared_fixture(id) && !explicit {
                    return Err("附属物类型或位置未核实".into());
                }
                let peer_id = match anchors.insert(k, Some(id)) {
                    None => None,
                    Some(Some(first))
                        if explicit && attachments::paired(&layout.file, first, id) =>
                    {
                        anchors.insert(k, None);
                        Some(first.to_owned())
                    }
                    _ => return Err("模板附属物落点重复".into()),
                };
                let template_front = layout.reviewed_front(m);
                if after[k].0 != template_front.unwrap_or(EMPTY) {
                    return Err(format!("附属物落点 ({x}, {y}) 需要空前景，请重新选点"));
                }
                if id == "pandora_chest" && frame.objects.iter().any(|o| o.id == id) {
                    return Err("本局已有潘多拉宝箱，请选择仅生成方块或更换模板".into());
                }
                members.push(Fixture {
                    owner: frame.owner.clone(),
                    id: m.id.clone(),
                    col: x as i32,
                    row: y as i32,
                    tile: after[k],
                    template_front,
                    reviewed: explicit,
                    peer_id,
                    peer: None,
                });
            }
        }
        if stamps.is_empty() && members.is_empty() {
            return Err("实占层与当前地图相同，没有需要写入的内容".into());
        }
        let summary = json!({"file":r.file,"variant":r.variant,"col":b.col,"row":b.row,"cells":layout.cells.len(),
            "changed_cells":stamps.len(),"layers":layers,"objects":members.len(),"overwritten":overwritten,"token":r.token,
            "skipped":if r.tiles_only || r.whole_room || r.charred_stones {0} else {layout.issues-repaired.len()}, "repairs":r.repairs,
            "whole_room":r.whole_room, "charred_stones":r.charred_stones,
            "actors":native.as_ref().map_or(0,|v|v.actors.len()),
            "optional_objects":native.as_ref().map_or(0,|v|v.optional.len()),
            "merged":if r.tiles_only {0} else {layout.report.merged},
            "tiles_only":r.tiles_only, "accept_review":r.accept_review});
        Ok(Self {
            request: r,
            name: layout.name.clone(),
            bounds: b,
            before,
            after,
            old_objects,
            stamps,
            members,
            summary,
            native,
        })
    }
    pub fn matches(&self, other: &Self) -> bool {
        self.native == other.native
            && self.summary == other.summary
            && self.before == other.before
            && self.after == other.after
            && self.old_objects == other.old_objects
            && self.stamps == other.stamps
            && self.members == other.members
    }
}
