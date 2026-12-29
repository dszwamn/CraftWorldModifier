//! Adapter for an already approved session. All item lookups use the
//! resident's current world. The renderer never supplies a slot or address.
use super::{Action, BTreeMap, Pending, Resident, Result, State};
use ctw_game::{Game, Item};
use ctw_memory::LiveProcess;

pub(super) struct Live<'a> {
    process: &'a mut LiveProcess,
    pending: &'a Pending,
    worker: u32,
    index: i32,
}

fn stock_row<'a>(items: &'a [Item], id: &str, index: i32) -> Result<&'a Item> {
    let mut found = items
        .iter()
        .filter(|i| i.name_en.eq_ignore_ascii_case(id) || i.index == index);
    let row = found.next().ok_or("装备已离开库存目录")?;
    if row.index != index || !row.name_en.eq_ignore_ascii_case(id) || found.next().is_some() {
        return Err("装备编号已变化或不唯一".into());
    }
    Ok(row)
}

fn resolve(process: &mut LiveProcess, p: &Pending) -> Result<(u32, i32)> {
    if process.pid != p.pid || !ctw_memory::supports_steam_write(process.read_only_build()) {
        return Err("游戏会话已切换或只读".into());
    }
    let roster = crate::read_dwarves_from(process);
    if !roster.ok || roster.skipped != 0 || roster.pid != Some(p.pid) {
        return Err("居民名单不完整".into());
    }
    let mut matches = roster
        .dwarves
        .iter()
        .filter(|d| d.name_key.as_ref() == Some(&p.name_key));
    let row = matches.next().ok_or("已换档或居民已离开")?;
    if matches.next().is_some() {
        return Err("居民身份不唯一".into());
    }
    Ok((crate::parse_address(&row.address)?, row.index))
}

impl<'a> Live<'a> {
    pub(super) fn open(process: &'a mut LiveProcess, pending: &'a Pending) -> Result<Self> {
        let (worker, index) = resolve(process, pending)?;
        Ok(Self {
            process,
            pending,
            worker,
            index,
        })
    }
    fn check_identity(&mut self) -> Result<()> {
        if resolve(self.process, self.pending)? != (self.worker, self.index) {
            return Err("居民或当前世界已变化".into());
        }
        Ok(())
    }
}

impl Resident for Live<'_> {
    fn read(&mut self) -> Result<State> {
        self.check_identity()?;
        let base = self.process.base;
        let path = self.process.image_path();
        let mut game = Game::new(self.process, base);
        let skills = game
            .read_personal_skills(self.worker)?
            .into_iter()
            .map(|s| (s.id, s.value))
            .collect();
        let gear = game
            .read_equipment_checked(self.worker)?
            .into_iter()
            .map(|s| (s.key.to_string(), s.value))
            .collect();
        let mut stock = BTreeMap::new();
        if !self.pending.batch.initial.stock.is_empty() {
            let items = game.read_items(path.as_deref())?;
            for (id, &(index, _)) in &self.pending.batch.initial.stock {
                let item = stock_row(&items, id, index)?;
                stock.insert(id.clone(), (index, item.qty));
            }
        }
        self.check_identity()?;
        Ok(State {
            skills,
            gear,
            stock,
        })
    }

    fn change(&mut self, action: &Action, from: &State, to: &State) -> Result<()> {
        self.check_identity()?;
        let base = self.process.base;
        match action {
            Action::Stock => {
                let path = self.process.image_path();
                let mut game = Game::new(self.process, base);
                let items = game.read_items(path.as_deref())?;
                let mut targets = Vec::new();
                let mut expected = Vec::new();
                for (id, &(index, qty)) in &to.stock {
                    let item = stock_row(&items, id, index)?;
                    if from.stock.get(id) != Some(&(index, item.qty)) {
                        return Err("换装库存有变化，已停止".into());
                    }
                    if item.qty != qty {
                        targets.push((item.slot, item.qty, qty));
                        expected.push((item.qty, qty));
                    }
                }
                if game.write_item_quantities_checked(&targets)? != expected {
                    return Err("换装库存回读不符".into());
                }
            }
            Action::Gear => {
                let mut game = Game::new(self.process, base);
                let before = game.read_equipment_checked(self.worker)?;
                if before.len() != from.gear.len()
                    || before
                        .iter()
                        .any(|s| from.gear.get(s.key) != Some(&s.value))
                {
                    return Err("换装前装备已变化".into());
                }
                let changes: Vec<_> = to
                    .gear
                    .iter()
                    .filter(|(key, v)| from.gear.get(*key) != Some(*v))
                    .map(|(key, &idx)| (key.as_str(), idx))
                    .collect();
                if game.write_equipment(self.worker, &changes)?.len() != changes.len() {
                    return Err("装备槽数量回读不符".into());
                }
            }
            Action::Skill(id) => {
                let address = format!("0x{:X}", self.worker);
                let result = match (from.skills.get(id), to.skills.get(id)) {
                    (Some(&old), Some(&n)) => {
                        let mut game = Game::new(self.process, base);
                        let actual =
                            game.write_personal_skill(self.worker, id, n.into(), Some(old.into()))?;
                        if actual != f64::from(n) {
                            return Err("技能值回读与目标不符".into());
                        }
                        return Ok(());
                    }
                    (None, Some(&n)) => {
                        crate::hook_personal_skill_add(address, id.clone(), Some(n.into()))
                    }
                    (Some(_), None) => crate::hook_personal_skill_remove(address, id.clone()),
                    _ => return Err("没有可执行的技能变更".into()),
                };
                if result["ok"] != true || result["changed"] != true || result["skill"] != *id {
                    return Err(result["error"]
                        .as_str()
                        .unwrap_or("技能槽变化未确认")
                        .to_owned());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_requires_a_unique_pair_of_name_and_index() {
        let row = Item {
            table: ctw_game::ItemTable {
                start: 0,
                count: 4,
                stride: 0x298,
            },
            index: 3,
            name_en: "Ring".into(),
            slot: 0,
            qty: 1,
            dec: 0,
            enc: 0,
            shop_qty: 0,
            shop_price: 0,
        };
        assert_eq!(
            stock_row(std::slice::from_ref(&row), "ring", 3).unwrap(),
            &row
        );
        for other in [
            Item {
                index: 4,
                ..row.clone()
            },
            Item {
                name_en: "other".into(),
                ..row.clone()
            },
            row.clone(),
        ] {
            assert!(stock_row(&[row.clone(), other], "ring", 3).is_err());
        }
        assert!(stock_row(&[row], "ring", 4).is_err());
    }
}
