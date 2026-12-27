//! Resolve each registration separately, even when the survey groups two rooms.
use super::*;
use models::{Library, Pattern};

#[derive(Clone, Debug, Serialize)]
pub(super) struct Plan {
    pub owner: Owner,
    pub registration: Registration,
    // Full context is rechecked but it never becomes a set of write targets.
    pub before: Vec<Tile>,
    pub surrounding: Vec<Object>,
    pub targets: Vec<Target>,
    pub members: Vec<Member>,
    // For a verified, tool-generated layout restore only the replaced words.
    pub restore: Option<Vec<crate::map_edit::blueprint::Stamp>>,
    pub site: Value,
}
impl Plan {
    pub fn layer_count(&self) -> usize {
        self.targets
            .iter()
            .map(|t| t.bits.count_ones() as usize)
            .sum()
    }
    pub fn token(&self) -> &str {
        self.site["token"].as_str().unwrap_or("")
    }
    pub fn require(&self, index: u32, token: &str) -> Result<()> {
        if index != self.registration.index || token.len() != 64 || token != self.token() {
            return Err(CHANGED.into());
        }
        if self.site["ready"] != true || (self.targets.is_empty() && self.members.is_empty()) {
            return Err("缺少可逐层核实的结构内容，已保留".into());
        }
        Ok(())
    }
}

pub(super) fn fixture(id: &str) -> bool {
    // Only room-defined permanent fixtures. Items, dragons' eggs, chests,
    // workers and objects dropped by the user have separate lifecycles.
    world_objects::cave_anchor(id)
        || matches!(
            id,
            "portal"
                | "primal_portal"
                | "prison_door"
                | "prison_door_mine"
                | "sand_room_door"
                | "sand_rune_door"
                | "ancient_door"
                | "alien_door"
                | "service_sand_temple"
                | "pyramid_spawner"
        )
}

fn occupied(t: Tile) -> u8 {
    u8::from(t.0 != EMPTY) | (u8::from(t.1 != EMPTY) << 1)
}

struct Match<'a> {
    pattern: Option<&'a Pattern>,
    reason: String,
    masks: BTreeMap<(usize, usize), u8>,
}
impl<'a> Match<'a> {
    fn resolve(lib: &'a Library, frame: &Frame, r: &Registration) -> Self {
        let b = r.bounds;
        match lib.identify(frame, r) {
            Ok(p) => Self {
                pattern: Some(p),
                reason: String::new(),
                masks: p
                    .cells
                    .iter()
                    .map(|&(x, y, t)| ((b.col + x, b.row + y), occupied(t)))
                    .collect(),
            },
            Err(reason) => Self {
                pattern: None,
                reason,
                masks: BTreeMap::new(),
            },
        }
    }
}

pub(super) fn project(frame: &Frame, library: &Library) -> Result<Vec<Plan>> {
    let matches: Vec<_> = frame
        .registrations
        .iter()
        .map(|r| Match::resolve(library, frame, r))
        .collect();
    let mut plans = vec![];
    for (i, registration) in frame.registrations.iter().enumerate() {
        let b = registration.bounds;
        let before = frame.region(b)?;
        let surrounding = frame.items(b);
        let layers = before
            .iter()
            .map(|&t| occupied(t).count_ones() as usize)
            .sum::<usize>();
        if layers == 0 && surrounding.is_empty() {
            continue;
        }
        let resolved = &matches[i];
        let others: Vec<_> = frame
            .registrations
            .iter()
            .enumerate()
            .filter(|(j, o)| *j != i && b.intersects(o.bounds))
            .map(|(j, o)| (o.bounds, &matches[j]))
            .collect();
        let mut targets = vec![];
        let mut members = vec![];
        let mut kept = vec![];
        let mut protected = BTreeSet::new();
        let mut overlap = 0;
        let mut name = format!("登记区域 {}", registration.index + 1);
        let mut file = String::new();
        let mut basis = "仅定位".to_string();
        let mut note = resolved.reason.clone();
        let mut missing = 0;
        if let Some(pattern) = resolved.pattern {
            name = pattern.name.clone();
            file = pattern.file.clone();
            basis = if let Some(n) = pattern.variant {
                format!("分段组合 {n} · 逐层吻合")
            } else {
                "固定模板 · 逐层吻合".into()
            };
            missing = pattern
                .markers
                .iter()
                .filter(|m| !surrounding.iter().any(|o| o.at(b, m)))
                .count();
        }
        for o in &surrounding {
            let declared = resolved
                .pattern
                .is_some_and(|p| p.markers.iter().filter(|m| o.at(b, m)).count() == 1);
            let shared = others.iter().any(|(other, m)| {
                other.contains(o.col, o.row)
                    && m.pattern
                        .is_none_or(|p| p.markers.iter().any(|marker| o.at(*other, marker)))
            });
            let reason = if !declared {
                "模板未声明"
            } else if !fixture(&o.id) {
                "独立物品或未经核实的设施"
            } else if shared {
                "与其他登记重叠"
            } else if !o.registered
                || matches!(o.serial, 0 | u32::MAX)
                || frame
                    .objects
                    .iter()
                    .filter(|a| a.serial == o.serial)
                    .count()
                    != 1
            {
                "本局编号不唯一"
            } else if surrounding
                .iter()
                .filter(|a| a.id == o.id && a.col == o.col && a.row == o.row)
                .count()
                != 1
            {
                "同格同类对象重复"
            } else {
                members.push(Member(o.clone()));
                continue;
            };
            let mut view = o.public();
            view["reason"] = json!(reason);
            kept.push(view);
            protected.insert((o.col, o.row));
        }
        for (&(x, y), &mask) in &resolved.masks {
            if protected.contains(&(x, y)) {
                continue;
            }
            let mut bits = mask;
            // An unknown overlapping registration can only subtract cells,
            // never authorize an additional deletion.
            for (bounds, other) in &others {
                if bounds.contains(x, y) {
                    bits &= !if other.pattern.is_some() {
                        other.masks.get(&(x, y)).copied().unwrap_or(0)
                    } else {
                        3
                    };
                }
            }
            if bits != mask {
                overlap += 1;
            }
            let (front, inner) = before[b.index(x, y)];
            if bits != 0 {
                targets.push(Target {
                    col: x as i32,
                    row: y as i32,
                    front,
                    inner,
                    bits,
                });
            }
        }
        targets.sort_by_key(|t| (t.row, t.col));
        if targets.len() > TOO_MANY || members.len() > 128 {
            note = "结构超出单次可核对范围，已保留".into();
            targets.clear();
            members.clear();
        }
        if resolved.pattern.is_some() && note.is_empty() {
            let mut reasons = vec![];
            if overlap > 0 {
                reasons.push(format!("保护 {overlap} 个重叠格"));
            }
            if missing > 0 {
                reasons.push(format!("{missing} 个模板对象不在原位"));
            }
            if !kept.is_empty() {
                reasons.push(format!("保留 {} 个未选对象及其锚点", kept.len()));
            }
            if members
                .iter()
                .any(|m| matches!(m.0.id.as_str(), "portal" | "primal_portal"))
            {
                reasons.push("包含主门，重进时游戏可能重建".into());
            }
            note = reasons.join(" · ");
        }
        let cx = b.col + b.width / 2;
        let cy = b.row + b.height / 2;
        let focus = members
            .iter()
            .find(|m| matches!(m.0.id.as_str(), "portal" | "primal_portal"))
            .or(members.first())
            .map(|o| (o.0.col, o.0.row))
            .or_else(|| {
                targets
                    .iter()
                    .map(|t| (t.col as usize, t.row as usize))
                    .min_by_key(|(x, y)| x.abs_diff(cx).pow(2) + y.abs_diff(cy).pow(2))
            })
            .or_else(|| surrounding.first().map(|o| (o.col, o.row)))
            .or_else(|| {
                before
                    .iter()
                    .position(|&t| occupied(t) != 0)
                    .map(|k| b.point(k))
            })
            .unwrap_or((cx, cy));
        let cells = targets
            .iter()
            .map(|t| [t.col, t.row, t.bits as i32])
            .collect::<Vec<_>>();
        let objects = members.iter().map(|o| o.0.public()).collect::<Vec<_>>();
        let ready = !targets.is_empty() || !members.is_empty();
        let own = resolved.pattern.map(|p| (&p.digest, p.variant));
        let digest = crate::save_snapshots::digest(
            &serde_json::to_vec(&(
                &frame.owner,
                registration,
                own,
                &before,
                &surrounding,
                &targets,
                &members,
            ))
            .map_err(|e| e.to_string())?,
        );
        let mut plan = Plan {
            owner: frame.owner.clone(),
            registration: registration.clone(),
            before,
            surrounding,
            targets,
            members,
            restore: None,
            site: Value::Null,
        };
        plan.site = json!({"record_index":registration.index,"name":name,"file":file,"basis":basis,
            "focus_col":focus.0,"focus_row":focus.1,"bounds":b,"ready":ready,"token":digest,
            "cells":cells,"objects":objects,"kept_objects":kept,"kept_layers":layers-plan.layer_count(),"note":note});
        plans.push(plan);
    }
    Ok(plans)
}
