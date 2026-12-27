//! Persistent receipts describe only the words changed and the entities
//! actually added by a placement. Rebuild live targets on every preview.
use super::archive::{self, Scope, Store};
use super::*;
use std::path::Path;

pub(super) const FIRST: u32 = 10_000;
pub(super) const MAX_RECEIPTS: usize = 256;
#[derive(Default)]
pub(in crate::structure_sites) struct History {
    owner: Option<Owner>,
    next: u32,
    entries: BTreeMap<u32, Placed>,
    restored: BTreeSet<u32>,
    store: Option<Store>,
    dirty: bool,
    issue: Option<String>,
}
pub(super) struct Placed {
    pub name: String,
    pub file: String,
    pub variant: usize,
    pub bounds: Bounds,
    pub overlaps: Vec<Registration>,
    pub changes: Vec<Stamp>,
    pub objects: Vec<Object>,
    // Permanently relinquished sides, aligned with changes. Once the player
    // has replaced a word, even placing the same material cannot reclaim it.
    pub protected: Vec<u8>,
}
fn mask(t: &Stamp) -> u8 {
    u8::from(t.before[0] != t.after[0]) + 2 * u8::from(t.before[1] != t.after[1])
}

impl History {
    pub(in crate::structure_sites) fn bind(&mut self, owner: &Owner) {
        if self.owner.as_ref() != Some(owner) {
            *self = Self {
                owner: Some(owner.clone()),
                next: FIRST,
                ..Self::default()
            };
        }
    }

    pub(super) fn load(
        &mut self,
        root: &Path,
        scope: Scope,
        frame: &Frame,
        names: BTreeMap<u16, String>,
    ) -> Result<()> {
        self.bind(&frame.owner);
        let (store, entries, next) = Store::open(root, scope, frame, names)?;
        self.restored = entries.keys().copied().collect();
        self.store = Some(store);
        self.entries = entries;
        self.next = next;
        self.issue = None;
        self.dirty = self
            .entries
            .values()
            .any(|p| p.objects.iter().any(|o| o.registered && o.addr == 0));
        self.observe(frame);
        self.flush();
        Ok(())
    }

    fn current(&mut self, p: &mut LiveProcess, f: &Frame) -> Result<()> {
        self.bind(&f.owner);
        let scope = Scope::current(p, &f.owner)?;
        if let Some(store) = &self.store {
            if store.scope != scope || !store.same_world(f, &self.entries) {
                *self = Self::default();
                self.bind(&f.owner);
            } else if store.check().is_ok() {
                self.issue = None;
                self.observe(f);
                self.flush();
                return Ok(());
            } else if self.dirty {
                return Err("记录有未保存的改动，其他窗口已更改记录文件".into());
            } else {
                // Never allow a stale, pre-refresh receipt to authorize removal.
                *self = Self::default();
                self.bind(&f.owner);
            }
        } else if !self.entries.is_empty() {
            // Some live placements were made without a stable identity.
            // Never merge them into a different slot discovered later.
            self.observe(f);
            return Ok(());
        }
        let world = f.owner.require(p)?.1;
        let names = crate::map_edit::structure_names(p, world)?;
        if Scope::current(p, &f.owner)? != scope {
            return Err(CHANGED.into());
        }
        self.load(&archive::root()?, scope, f, names)
    }

    pub(in crate::structure_sites) fn connect(&mut self, p: &mut LiveProcess, f: &Frame) {
        if let Err(e) = self.current(p, f) {
            self.issue = Some(e);
        }
    }

    fn observe(&mut self, f: &Frame) {
        if self.entries.is_empty() {
            return;
        }
        // A collision invalidates ownership even if the original is still in
        // this frame. Otherwise a replacement could become deletable after
        // the old instance disappears or the save is loaded again.
        let mut by_serial = BTreeMap::<u32, Option<&Object>>::new();
        let mut addresses = BTreeSet::new();
        let mut ambiguous = BTreeSet::new();
        for item in &f.objects {
            by_serial
                .entry(item.serial)
                .and_modify(|v| *v = None)
                .or_insert(Some(item));
            if !addresses.insert(item.addr) {
                ambiguous.insert(item.addr);
            }
        }
        for record in self.entries.values_mut() {
            for (stamp, skip) in record.changes.iter().zip(&mut record.protected) {
                let Some((a, b)) = f.at(stamp.col as usize, stamp.row as usize) else {
                    continue;
                };
                let different = u8::from(a != stamp.after[0]) + 2 * u8::from(b != stamp.after[1]);
                let retire = different & mask(stamp);
                self.dirty |= retire & !*skip != 0;
                *skip |= retire;
            }
            for o in &mut record.objects {
                if o.registered
                    && (matches!(o.serial, 0 | u32::MAX)
                        || o.addr == 0
                        || by_serial.get(&o.serial).copied().flatten() != Some(&*o)
                        || ambiguous.contains(&o.addr))
                {
                    o.registered = false;
                    self.dirty = true;
                }
            }
        }
    }

    // A refresh can see a player take down a wall before it is rebuilt.
    // Use the displayed sample only as a hint. The caller re-reads under
    // ACTION so an old map refresh cannot retire a newer placement.
    pub(in crate::structure_sites) fn changed_on_map(
        &self,
        owner: &Owner,
        width: usize,
        front: &[i64],
        inner: &[i64],
    ) -> bool {
        if self.owner.as_ref() != Some(owner) || self.store.is_none() || self.issue.is_some() {
            return false;
        }
        self.entries.values().any(|e| {
            e.changes.iter().zip(&e.protected).any(|(t, skip)| {
                let at = t.row as usize * width + t.col as usize;
                let bits = mask(t) & !*skip;
                (bits & 1 != 0 && front.get(at).is_some_and(|&v| v != i64::from(t.after[0])))
                    || (bits & 2 != 0 && inner.get(at).is_some_and(|&v| v != i64::from(t.after[1])))
            })
        })
    }

    pub(super) fn protect(&mut self, edits: &[(u32, u32, u8)]) {
        if self.entries.is_empty() || edits.is_empty() {
            return;
        }
        let mut changed = BTreeMap::<_, u8>::new();
        for &(x, y, bits) in edits {
            *changed.entry((x, y)).or_default() |= bits;
        }
        for record in self.entries.values_mut() {
            for (t, skip) in record.changes.iter().zip(&mut record.protected) {
                if let Some(bits) = changed.get(&(t.col as u32, t.row as u32)) {
                    let retire = *bits & mask(t);
                    self.dirty |= retire & !*skip != 0;
                    *skip |= retire;
                }
            }
        }
    }

    pub(in crate::structure_sites) fn edited(
        &mut self,
        p: &mut LiveProcess,
        owner: &Owner,
        edits: &[(u32, u32, u8)],
    ) -> Result<()> {
        self.bind(owner);
        let stale = self
            .store
            .as_ref()
            .is_some_and(|store| store.check().is_err());
        if (self.store.is_none() && self.entries.is_empty()) || stale {
            let root = archive::root()?;
            if !root.is_dir() {
                return Ok(());
            }
            let scope = Scope::current(p, owner)?;
            if !scope.folder(&root)?.is_dir() {
                return Ok(());
            }
            // Editing can be the first operation after a tool restart.
            let f = Frame::read(p, owner)?;
            self.current(p, &f)?;
        }
        if self.entries.is_empty() {
            return Ok(());
        }
        if let Some(store) = &self.store {
            if store.scope != Scope::current(p, owner)? {
                return Err(CHANGED.into());
            }
            if let Some(issue) = &self.issue {
                if !self.dirty {
                    return Err(issue.clone());
                }
            }
        }
        self.protect(edits);
        self.flush();
        if let Some(reason) = self.issue.as_ref() {
            return Err(reason.clone());
        }
        Ok(())
    }

    pub(in crate::structure_sites) fn flush(&mut self) {
        if !self.dirty {
            return;
        }
        let Some(store) = &mut self.store else {
            return;
        };
        match store.save(&self.entries, self.next) {
            Ok(()) => {
                self.dirty = false;
                self.issue = None;
            }
            Err(e) => self.issue = Some(format!("记录未保存 · {e}")),
        }
    }

    pub(in crate::structure_sites) fn report(&self, v: &mut Value) {
        if let Some(error) = &self.issue {
            v["history_warning"] = json!(error);
        }
        if v["record_index"].as_u64().is_some() {
            v["persisted"] = json!(self.saved());
        }
    }

    fn saved(&self) -> bool {
        self.store.is_some() && !self.dirty && self.issue.is_none()
    }

    pub(in crate::structure_sites) fn require_live(&self, index: u32) -> Result<()> {
        if self.entries.contains_key(&index) && self.store.is_some() {
            if let Some(err) = &self.issue {
                return Err(err.clone());
            }
            self.store.as_ref().unwrap().check()?;
        }
        Ok(())
    }

    pub(super) fn capacity(&self) -> Result<()> {
        if let Some(store) = &self.store {
            if let Some(reason) = &self.issue {
                return Err(reason.clone());
            }
            store.check()?;
        }
        if self.entries.len() >= MAX_RECEIPTS || self.next == u32::MAX {
            return Err("本局生成记录已满，请先移除不需要的结构".into());
        }
        Ok(())
    }
    pub(super) fn add(&mut self, p: Placed) -> u32 {
        let key = self.next;
        self.next += 1;
        // A later placement cannot hand an older receipt ownership of a new layer.
        self.protect(
            &p.changes
                .iter()
                .map(|t| (t.col as u32, t.row as u32, mask(t)))
                .collect::<Vec<_>>(),
        );
        self.entries.insert(key, p);
        self.dirty = true;
        key
    }

    #[cfg(test)]
    pub(in crate::structure_sites) fn forget(&mut self, index: u32) -> bool {
        let removed = self.entries.remove(&index).is_some();
        self.dirty |= removed;
        removed
    }

    pub(in crate::structure_sites) fn settle(&mut self, plan: &plan::Plan, reply: &mut Value) {
        let index = plan.registration.index;
        let Some(record) = self.entries.get_mut(&index) else {
            return;
        };
        // Never retry an object that was already confirmed gone. Retain the
        // unprocessed part after an interruption or a protected overlap.
        let count = if reply["verified"] == true {
            plan.members.len()
        } else {
            reply["deleted_objects"].as_u64().unwrap_or(0) as usize
        };
        record
            .objects
            .retain(|o| o.registered && !plan.members.iter().take(count).any(|m| m.0 == *o));
        if reply["verified"] == true {
            let done: BTreeMap<_, _> = plan
                .targets
                .iter()
                .map(|t| ((t.col, t.row), t.bits))
                .collect();
            for (s, skip) in record.changes.iter().zip(&mut record.protected) {
                *skip |= done.get(&(s.col, s.row)).copied().unwrap_or(0);
            }
        }
        let pending = record.objects.len()
            + record
                .changes
                .iter()
                .zip(&record.protected)
                .filter(|(t, skip)| mask(t) & !**skip != 0)
                .count();
        if pending == 0 {
            self.entries.remove(&index);
            self.restored.remove(&index);
        } else if reply["verified"] == true {
            reply["history_warning"] = json!("受保护的内容未移除，保留剩余记录供复查");
        }
        self.dirty = true;
        self.flush();
        self.report(reply);
    }

    // A natural room overlapping a player placement may subtract from its
    // target set, but must never adopt the recorded layers or its anchors.
    pub(in crate::structure_sites) fn protect_rooms(&self, plans: &mut [plan::Plan]) -> Result<()> {
        if self.entries.is_empty() {
            return Ok(());
        }
        let mut reserved = BTreeMap::<_, u8>::new();
        let mut anchors = BTreeSet::new();
        for entry in self.entries.values() {
            for t in &entry.changes {
                *reserved.entry((t.col, t.row)).or_default() |= mask(t);
            }
            for o in &entry.objects {
                anchors.insert((o.col, o.row));
            }
        }
        for p in plans {
            let original = p.layer_count();
            let objects = p.members.len();
            for t in &mut p.targets {
                t.bits &= !reserved.get(&(t.col, t.row)).copied().unwrap_or(0);
                if anchors.contains(&(t.col as usize, t.row as usize)) {
                    t.bits = 0;
                }
            }
            p.targets.retain(|t| t.bits != 0);
            p.members.retain(|m| {
                let keep = anchors.contains(&(m.0.col, m.0.row));
                if keep {
                    let mut row = m.0.public();
                    row["reason"] = json!("手动结构的附属物位置");
                    if let Some(list) = p.site["kept_objects"].as_array_mut() {
                        list.push(row);
                    }
                }
                !keep
            });
            let delta = original - p.layer_count();
            if delta == 0 && p.members.len() == objects {
                continue;
            }
            let token = hash(&(p.token(), &p.targets, &p.members))?;
            p.site["token"] = json!(token);
            p.site["ready"] = json!(!p.targets.is_empty() || !p.members.is_empty());
            p.site["cells"] = json!(p
                .targets
                .iter()
                .map(|t| [t.col, t.row, t.bits as i32])
                .collect::<Vec<_>>());
            p.site["objects"] = json!(p.members.iter().map(|m| m.0.public()).collect::<Vec<_>>());
            p.site["kept_layers"] =
                json!(p.site["kept_layers"].as_u64().unwrap_or(0) + delta as u64);
            let note = p.site["note"].as_str().unwrap_or("");
            p.site["note"] = json!(format!(
                "{}已保留手动结构的 {delta} 层和 {} 个对象",
                if note.is_empty() {
                    String::new()
                } else {
                    format!("{note} · ")
                },
                objects - p.members.len()
            ));
        }
        Ok(())
    }

    pub(super) fn occupied(&self, frame: &Frame) -> BTreeSet<(usize, usize)> {
        self.entries
            .values()
            .flat_map(|p| p.changes.iter().zip(&p.protected))
            .filter_map(|(t, skip)| {
                let (x, y) = (t.col as usize, t.row as usize);
                let (a, b) = frame.at(x, y)?;
                let matches = u8::from(a == t.after[0]) + 2 * u8::from(b == t.after[1]);
                (mask(t) & !*skip & matches != 0).then_some((x, y))
            })
            .collect()
    }

    pub(in crate::structure_sites) fn plans(&mut self, frame: &Frame) -> Result<Vec<plan::Plan>> {
        self.bind(&frame.owner);
        // If the current slot is temporarily unavailable, the old file must
        // not be rewritten or its receipts projected on a different world.
        if self.store.is_some() && self.issue.is_some() && !self.dirty {
            return Ok(Vec::new());
        }
        if self.issue.is_none() || self.store.is_none() {
            self.observe(frame);
            self.flush();
        }
        self.entries
            .iter()
            .rev()
            .map(|(&idx, p)| {
                let mut plan = p.plan(frame, idx)?;
                if let Some(store) = &self.store {
                    plan.site["token"] = json!(hash(&(plan.token(), store.revision()))?);
                }
                plan.site["persisted"] = json!(self.saved());
                plan.site["restored"] = json!(self.restored.contains(&idx));
                if self.restored.contains(&idx) {
                    plan.site["basis"] = json!("按生成时的实际图层核对");
                }
                if self.issue.is_some() && self.store.is_some() {
                    plan.site["ready"] = json!(false);
                    plan.site["note"] = json!("记录有变化，请重新扫描");
                }
                Ok(plan)
            })
            .collect()
    }
}

impl Placed {
    fn plan(&self, frame: &Frame, index: u32) -> Result<plan::Plan> {
        let b = self.bounds;
        let before = frame.region(b)?;
        let surrounding = frame.near(b);
        // A new natural registration can never be claimed by an old tool receipt.
        // An empty gap in an existing room was already checked at placement.
        // Its bounding box alone must not prevent undo of a verified change.
        let shared = |x, y| {
            frame
                .registrations
                .iter()
                .any(|r| r.bounds.contains(x, y) && !self.overlaps.contains(r))
        };
        let mut members = vec![];
        let mut kept = vec![];
        let mut fixed = Vec::new();
        for o in &surrounding {
            if self.objects.contains(o)
                && o.registered
                && o.serial != 0
                && !shared(o.col, o.row)
                && frame
                    .objects
                    .iter()
                    .filter(|i| i.serial == o.serial || i.addr == o.addr)
                    .count()
                    == 1
            {
                members.push(Member(o.clone()));
            } else {
                let mut copy = o.public();
                copy["reason"] = json!("非本次新增或归属已变");
                kept.push(copy);
                fixed.push(o.protection(frame.unit));
            }
        }
        let mut reverse = Vec::new();
        let mut targets = vec![];
        let mut replaced = 0;
        for (t, skip) in self.changes.iter().zip(&self.protected) {
            let (x, y) = (t.col as usize, t.row as usize);
            if !b.contains(x, y) {
                return Err(CHANGED.into());
            }
            if fixed.iter().any(|area| area.contains(x, y)) || shared(x, y) {
                continue;
            }
            let (a, i) = before[b.index(x, y)];
            let current = [a, i];
            let mut original = current;
            let mut bits = 0;
            for side in 0..2 {
                if skip & (1 << side) == 0
                    && t.before[side] != t.after[side]
                    && current[side] == t.after[side]
                {
                    bits |= 1 << side;
                    original[side] = t.before[side];
                    replaced += usize::from(t.before[side] != EMPTY);
                }
            }
            if bits == 0 {
                continue;
            }
            reverse.push(Stamp {
                col: t.col,
                row: t.row,
                before: original,
                after: current,
            });
            targets.push(Target {
                col: t.col,
                row: t.row,
                front: a,
                inner: i,
                bits,
            });
        }
        let registration = Registration {
            index,
            kind: u32::MAX,
            bounds: b,
            anchor: [0; 4],
        };
        let token = hash(&(
            &frame.owner,
            &registration,
            &self.file,
            self.variant,
            &self.protected,
            &before,
            &surrounding,
            &reverse,
            &members,
        ))?;
        let ready = !targets.is_empty() || !members.is_empty();
        let focus = members
            .first()
            .map(|m| (m.0.col, m.0.row))
            .or_else(|| {
                targets
                    .iter()
                    .map(|t| (t.col as usize, t.row as usize))
                    .min_by_key(|(x, y)| {
                        x.abs_diff(b.col + b.width / 2) + y.abs_diff(b.row + b.height / 2)
                    })
            })
            .unwrap_or((b.col + b.width / 2, b.row + b.height / 2));
        let kept_layers = before
            .iter()
            .map(|&(a, b)| usize::from(a != EMPTY) + usize::from(b != EMPTY))
            .sum::<usize>()
            - targets
                .iter()
                .map(|t| t.bits.count_ones() as usize)
                .sum::<usize>();
        let protected_layers = self
            .changes
            .iter()
            .map(|s| mask(s).count_ones() as usize)
            .sum::<usize>()
            - targets
                .iter()
                .map(|t| t.bits.count_ones() as usize)
                .sum::<usize>();
        let mut notes = vec![];
        if !ready {
            notes.push("已无可复原的本次新增内容".to_string());
        }
        if replaced > 0 {
            notes.push(format!("移除时还原 {replaced} 层原地形"));
        }
        if protected_layers > 0 || members.len() != self.objects.len() {
            notes.push("只处理仍吻合的本次改动".into());
        }
        let site = json!({"record_index":index,"generated":true,"name":self.name,"file":self.file,
            "focus_col":focus.0,"focus_row":focus.1,"bounds":b,"basis":"本次生成 · 已核对前后差异",
            "token":token,"ready":ready,"note":notes.join(" · "),"restored_layers":replaced,"protected_layers":protected_layers,
            "cells":targets.iter().map(|t|[t.col,t.row,t.bits as i32]).collect::<Vec<_>>(),
            "objects":members.iter().map(|m|m.0.public()).collect::<Vec<_>>(),"kept_objects":kept,"kept_layers":kept_layers});
        Ok(plan::Plan {
            owner: frame.owner.clone(),
            registration,
            before,
            surrounding,
            targets,
            members,
            restore: Some(reverse),
            site,
        })
    }
}
