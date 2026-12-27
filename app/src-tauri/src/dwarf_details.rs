//! A detail read belongs to one roster entry on one connection. Positions,
//! health and satiety may change while the request is in flight.
use ctw_game::{Dwarf, Game};
use ctw_memory::LiveProcess;
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub(super) enum Target {
    Index(i32),
    Address(u32),
}

impl Target {
    fn resolve(self, rows: &[Dwarf]) -> Result<&Dwarf, String> {
        let mut found = rows.iter().filter(|row| match self {
            Self::Index(index) => row.index == index,
            Self::Address(address) => row.address == address,
        });
        let first = found.next().ok_or("矮人已离开或名单已刷新")?;
        if found.next().is_some() {
            return Err("矮人身份不唯一，请刷新".into());
        }
        Ok(first)
    }
}

fn same_worker(a: &Dwarf, b: &Dwarf) -> bool {
    a.index == b.index
        && a.address == b.address
        && a.name == b.name
        && a.gender == b.gender
        && a.hero == b.hero
}

pub(super) fn read(
    target: Target,
    detail: impl FnOnce(&mut Game<'_, LiveProcess>, u32, Option<&str>, &Dwarf) -> Result<Value, String>,
) -> Result<Value, String> {
    let mut process = LiveProcess::attach(super::GAME_EXE).map_err(|e| format!("附加失败: {e}"))?;
    let (pid, base, image) = (process.pid, process.base, process.image_path());
    let world = super::world_session::source(&mut process);
    let mut game = Game::new(&mut process, base);
    let image = image.as_deref();
    let before = game.read_dwarf_roster(image)?;
    let worker = target.resolve(&before.rows)?;
    let mut result = detail(&mut game, pid, image, worker)?;
    let after = game.read_dwarf_roster(image)?;
    if !same_worker(worker, target.resolve(&after.rows)?) {
        return Err("读取期间矮人身份已变化，请刷新".into());
    }
    if super::world_session::source(&mut process) != world {
        return Err("读取居民详情期间世界已切换，请刷新".into());
    }
    result["world_session"] = json!(world);
    result["pid"] = json!(pid);
    result["idx"] = json!(worker.index);
    result["address"] = json!(format!("0x{:X}", worker.address));
    result["native_name"] = json!(worker.name);
    if let Some(hero) = worker.hero {
        result["hero"] = json!({"id":hero.id,"serial":hero.serial,"title":hero.title});
    }
    result["gender"] = json!(if worker.gender == 0 { "男" } else { "女" });
    Ok(result)
}

pub(super) fn by_address(
    address: &str,
    detail: impl FnOnce(&mut Game<'_, LiveProcess>, u32) -> Result<Value, String>,
) -> Value {
    super::parse_address(address)
        .and_then(|key| {
            read(Target::Address(key), |game, _, _, worker| {
                detail(game, worker.address)
            })
        })
        .unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Dwarf {
        Dwarf {
            hero: None,
            max_satiety: 10.,
            index: 5,
            address: 0x10000,
            name: "样本".into(),
            gender: 1,
            x: 1.,
            y: 2.,
            hp: None,
            max_hp: None,
            satiety: None,
        }
    }

    #[test]
    fn resolve_by_original_index_or_identity_rejects_ambiguity() {
        let row = sample();
        let input = std::slice::from_ref(&row);
        for key in [Target::Index(row.index), Target::Address(row.address)] {
            assert_eq!(key.resolve(input).unwrap(), &row);
            assert!(key.resolve(&[]).is_err());
            assert!(key.resolve(&[row.clone(), row.clone()]).is_err());
        }
        assert!(Target::Index(0).resolve(input).is_err());
        assert!(Target::Address(row.address + 4).resolve(input).is_err());
    }

    #[test]
    fn movement_is_allowed_but_reuse_or_reordering_invalidates_the_detail() {
        let row = sample();
        assert!(same_worker(
            &row,
            &Dwarf {
                x: 100.,
                y: 200.,
                hp: Some(7.),
                ..sample()
            }
        ));
        for other in [
            Dwarf {
                index: 4,
                ..sample()
            },
            Dwarf {
                address: 0x20000,
                ..sample()
            },
            Dwarf {
                gender: 0,
                ..sample()
            },
            Dwarf {
                name: "其他".into(),
                ..sample()
            },
        ] {
            assert!(!same_worker(&row, &other));
        }
    }
}
