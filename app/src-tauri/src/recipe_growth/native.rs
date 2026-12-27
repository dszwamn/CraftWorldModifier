//! Single-player, Steam 27594712. The game owns every ingredient allocation.
//! Like the Python editor, ask the update thread for real vector storage.
//! Copying nine trivial Ingredient entries into a PRIVATE array lets us
//! verify all of it before swapping even one word in the selected recipe.
//! A data-only scratch block holds two headers and the constructor input.
//! Its contents are never adopted as the live recipe allocation.
use super::*;
use crate::{save_snapshots::digest, slot_storage::Stage};
use ctw_memory::{MemorySource, STEAM_27594712};

const CELLS: u32 = GRID_SIZE as u32 * 8;
const INPUT: u32 = 16;
const DATA: u32 = 32;
const SIZE: usize = DATA as usize + CELLS as usize;
const CHANGED: &str = "配方来源或游戏世界已变化，请刷新后再操作";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    CopyNine,
    Release,
}

impl Action {
    // CraftWorld_steam.pdb: Array<Recipe::Ingredient> copy constructor
    // and destructor (12-byte array, 8-byte value, NOT Ingredient2).
    fn definition(self) -> (u32, usize, &'static str) {
        match self {
            Self::CopyNine => (
                0x30c910,
                171,
                "69087a3ba3ba484bdfa863dda4fe85a580de1bc7ac929b5fa277ed97b7419830",
            ),
            Self::Release => (
                0x2061a0,
                75,
                "16ab13a55628203b2c0cb1039074b23f745860b1f763d9ac1077b82a8f5127dd",
            ),
        }
    }
    fn checked(self, p: &LiveProcess) -> Result<u32, String> {
        let (offset, len, expected) = self.definition();
        if p.read_only_build() != Some(STEAM_27594712) {
            return Err(CHANGED.into());
        }
        let addr = p.base.checked_add(offset).ok_or(CHANGED)?;
        if !p
            .read_bytes(addr, len)
            .is_ok_and(|raw| digest(&raw) == expected)
        {
            return Err("本版游戏的材料容器与已核对版本不同，未改变配方".to_owned());
        }
        Ok(addr)
    }
}
pub(super) fn available(p: &LiveProcess) -> Result<(), String> {
    Action::CopyNine.checked(p)?;
    Action::Release.checked(p)?;
    Ok(())
}

#[derive(Clone, Copy)]
pub(crate) struct Inputs {
    pub(crate) world_slot: u32,
    pub(crate) world: u32,
    pub(crate) function: u32,
    pub(crate) target: u32,
    pub(crate) source: u32,
    pub(crate) action: Action,
}

struct Scratch<'a> {
    session: &'a str,
    before: &'a RecipeGrid,
    addr: u32,
    bytes: [u8; SIZE],
}
pub(crate) struct Step<'a> {
    scratch: &'a Scratch<'a>,
    // Only a verified, detached vector can be retired. Never release a
    // pointer passed by a caller or a range still used by any recipe.
    detached: Option<(u32, bool, [u32; 3])>,
}

fn words(raw: &[u8]) -> [u32; 3] {
    std::array::from_fn(|i| u32::from_le_bytes(raw[i * 4..i * 4 + 4].try_into().unwrap()))
}
fn init(addr: u32, material: u32) -> Result<[u8; SIZE], String> {
    let end = addr.checked_add(SIZE as u32).ok_or(CHANGED)?;
    if addr < 0x10000 || end >= 0xfff00000 || addr % 4 != 0 {
        return Err(CHANGED.into());
    }
    let mut result = [0; SIZE];
    let source = [addr + DATA, end, end];
    for (i, v) in source.iter().enumerate() {
        let off = INPUT as usize + 4 * i;
        result[off..off + 4].copy_from_slice(&v.to_le_bytes());
    }
    for (i, cell) in result[DATA as usize..].chunks_exact_mut(8).enumerate() {
        cell[..4].copy_from_slice(&material.to_le_bytes());
        cell[4..].copy_from_slice(&((i + 1) as u32).to_le_bytes());
    }
    Ok(result)
}

impl Step<'_> {
    pub(crate) fn inputs(&self, p: &mut LiveProcess) -> Result<Inputs, String> {
        let action = if self.detached.is_some() {
            Action::Release
        } else {
            Action::CopyNine
        };
        let s = self.scratch;
        let function = action.checked(p)?;
        let world_slot = p
            .base
            .checked_add(ctw_game::read_layout::ReadLayout::for_build(Some(STEAM_27594712)).world)
            .ok_or(CHANGED)?;
        let world = read_u32(p, world_slot)?;
        if !ctw_game::valid_runtime_pointer(world as i32)
            || crate::world_session::source(p).as_deref() != Some(s.session)
        {
            return Err(CHANGED.into());
        }
        Ok(Inputs {
            world_slot,
            world,
            function,
            target: s.addr,
            source: if action == Action::CopyNine {
                s.addr + INPUT
            } else {
                0
            },
            action,
        })
    }

    pub(crate) fn recheck(&self, p: &mut LiveProcess) -> Result<(), String> {
        self.inputs(p)?;
        let s = self.scratch;
        let block = p.read_bytes(s.addr, SIZE).map_err(|e| e.to_string())?;
        if block.len() != SIZE || block[12..] != s.bytes[12..] {
            return Err(CHANGED.into());
        }
        let base = p.base;
        let game = Game::new(p, base);
        if let Some((fresh, transferred, expected)) = self.detached {
            if words(&block) != expected
                || game.detached_recipe_materials(s.before, s.addr, fresh, transferred)? != expected
            {
                return Err("待释放材料已变化，保留原现场".into());
            }
        } else if block[..12] != [0u8; 12] || game.read_recipe_grid(&s.before.name)? != *s.before {
            return Err(CHANGED.into());
        }
        Ok(())
    }
}

fn verify_copy(p: &impl MemorySource, addr: u32, expected: &[u8; SIZE]) -> Result<u32, String> {
    let block = p.read(addr, SIZE).map_err(|e| e.to_string())?;
    if block.len() != SIZE || block[12..] != expected[12..] {
        return Err(CHANGED.into());
    }
    let [first, end, limit] = words(&block);
    if first < 0x10000
        || first % 4 != 0
        || first.checked_add(CELLS) != Some(limit)
        || end != limit
        || limit >= 0xfff00000
        || (first < addr + SIZE as u32 && addr < limit)
    {
        return Err("游戏未提供独立的九格材料列表，原配方未变".into());
    }
    if !p
        .read(first, CELLS as usize)
        .is_ok_and(|v| v == expected[DATA as usize..])
    {
        return Err("九格预留空间与原生拷贝不符，原配方未变".to_owned());
    }
    Ok(first)
}

impl Scratch<'_> {
    fn reserve(&self, p: &mut LiveProcess) -> Result<Stage, String> {
        let copy = Step {
            scratch: self,
            detached: None,
        };
        let result = write_verified(p, self.addr, &self.bytes)
            .and_then(|_| copy.recheck(p))
            .map_err(|e| (false, e))
            .and_then(|_| crate::pets::run_ingredient_step(p, &copy));
        if let Err((submitted, reason)) = result {
            // A late game-thread operation may still hold the borrowed
            // input list. Only reclaim a never-submitted block here.
            if !submitted {
                let _ = p.free(self.addr);
            }
            return Err(reason);
        }
        let data = verify_copy(p, self.addr, &self.bytes)?;
        // Only the new, private array can be shortened. The material words
        // are trivial values and the recipe has not been touched.
        write_verified(p, self.addr + 4, &data.to_le_bytes())?;
        let original = [data, data, data + CELLS]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        Ok(Stage {
            header: self.addr,
            data,
            original,
        })
    }
    fn retire(&self, p: &mut LiveProcess, fresh: u32, transferred: bool) -> Result<(), String> {
        let base = p.base;
        let expected = Game::new(p, base).detached_recipe_materials(
            self.before,
            self.addr,
            fresh,
            transferred,
        )?;
        if expected != [0; 3] {
            let drop = Step {
                scratch: self,
                detached: Some((fresh, transferred, expected)),
            };
            crate::pets::run_ingredient_step(p, &drop).map_err(|(_, e)| e)?;
            if !p.read_bytes(self.addr, 12).is_ok_and(|v| v == [0; 12]) {
                return Err("尚未确认旧材料已释放".into());
            }
        }
        p.free(self.addr).map_err(|e| e.to_string())
    }
}

/// Keep cleanup separate from commit: a delayed release cannot turn a
/// verified successful edit into a request the user might send twice.
pub(super) fn save(
    p: &mut LiveProcess,
    before: &RecipeGrid,
    grid: &[String; GRID_SIZE],
    entries: &[(u32, u32)],
    amount: Option<u32>,
    session: &str,
) -> Result<(RecipeGrid, Option<String>), String> {
    available(p)?;
    crate::pets::check_item_update(p)?;
    if crate::world_session::source(p).as_deref() != Some(session) {
        return Err(CHANGED.into());
    }
    let material = entries.first().ok_or("未提供本局配方材料")?.0;
    let addr = p.allocate_data(SIZE).map_err(|e| e.to_string())?;
    let bytes = init(addr, material).inspect_err(|_| {
        let _ = p.free(addr);
    })?;
    let scratch = Scratch {
        addr,
        bytes,
        session,
        before,
    };
    let stage = scratch.reserve(p)?;
    let result = (|| {
        let _pause = p.suspend().map_err(|e| e.to_string())?;
        if crate::world_session::source(p).as_deref() != Some(session) {
            return Err(CHANGED.into());
        }
        let base = p.base;
        Game::new(p, base).save_recipe_with_output(before, amount, |game, updated| {
            commit_reserved(game, &stage, updated, grid, entries)
        })
    })();
    let cleanup = scratch.retire(p, stage.data, result.is_ok()).err();
    match result {
        Ok(after) => Ok((after, cleanup)),
        Err(e) => Err(if let Some(warning) = cleanup {
            format!("{e}。请刷新核对 · {warning}")
        } else {
            e
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::MockMemory;
    #[test]
    fn only_a_deep_copy_of_nine_cells_can_be_accepted() {
        let addr = 0x120000;
        let mut model = init(addr, 5).unwrap();
        assert_eq!(words(&model), [0; 3]);
        assert_eq!(
            words(&model[INPUT as usize..]),
            [addr + DATA, addr + SIZE as u32, addr + SIZE as u32]
        );
        for (i, pair) in model[DATA as usize..].chunks_exact(8).enumerate() {
            assert_eq!(pair[..4], 5u32.to_le_bytes());
            assert_eq!(pair[4..], ((i + 1) as u32).to_le_bytes());
        }
        assert!(init(0xFFFF_FFFF, 5).is_err());
        assert!(init(0x0000_0000, 5).is_err());
        let original = model;
        let fresh: u32 = 0x220000;
        let mut mem = MockMemory::new();
        mem.map(fresh, model[DATA as usize..].to_vec())
            .map(addr, model.to_vec());
        for fields in [
            [0, 0, 0],
            [addr + DATA, addr + SIZE as u32, addr + SIZE as u32],
            [fresh, fresh + 16, fresh + 72],
            [fresh, fresh + 72, fresh + 80],
            [fresh, fresh + 72, fresh + 72],
        ] {
            for (chunk, word) in model[..12].chunks_exact_mut(4).zip(fields) {
                chunk.copy_from_slice(&word.to_le_bytes());
            }
            mem.write(addr, &model).unwrap();
            assert_eq!(
                verify_copy(&mem, addr, &original).is_ok(),
                fields == [fresh, fresh + 72, fresh + 72]
            );
        }
        mem.write(fresh + 4, &[2]).unwrap();
        assert!(verify_copy(&mem, addr, &original).is_err());
    }

    // Never tick the world with a test recipe. The game creates and
    // destroys its own private storage before/after the paused transaction.
    // Restore the exact original container before resuming, even if the
    // in-place verification returns an error.
    #[test]
    #[ignore = "Loaded unmodified ladder only. Temporarily exchange the actual material list during one pause, restore the exact original header before resume."]
    fn current_paused_ladder_round_trip() {
        let mut p = crate::attach_recipe_process(false).unwrap();
        let session = crate::world_session::source(&mut p).unwrap();
        let base = p.base;
        available(&p).unwrap();
        let image = p.image_path();
        let mut game = Game::new(&mut p, base);
        let before = game.read_recipe_grid("ladder").unwrap();
        let wood = game
            .read_items(image.as_deref())
            .unwrap()
            .into_iter()
            .filter(|v| v.name_en.eq_ignore_ascii_case("wood"))
            .collect::<Vec<_>>();
        assert_eq!(wood.len(), 1);
        let wood = wood[0].index as u32;
        assert_eq!(before.capacity(), 2);
        assert_eq!(before.grid, ["", "wood", "", "", "wood", "", "", "", ""]);
        let revision = before.revision(p.pid);
        let recipe = u32::from_str_radix(revision.split(':').nth(2).unwrap(), 16).unwrap();
        let raw = p.read_bytes(recipe, 0x10c).unwrap();
        let original_start = words(&raw[0x80..])[0];
        let old_data = p.read_bytes(original_start, 16).unwrap();
        let addr = p.allocate_data(SIZE).unwrap();
        let scratch = Scratch {
            addr,
            bytes: init(addr, wood).unwrap(),
            session: &session,
            before: &before,
        };
        let stage = scratch.reserve(&mut p).unwrap();
        let mut three = before.grid.clone();
        three[8] = "wood".into();
        let entries = [(wood, 2), (wood, 5), (wood, 9)];
        let nine = std::array::from_fn(|_| String::from("wood"));
        let all = (1..=9).map(|j| (wood, j)).collect::<Vec<_>>();
        let elapsed = std::time::Instant::now();
        let test = {
            let _pause = p.suspend().unwrap();
            assert_eq!(
                crate::world_session::source(&mut p).as_deref(),
                Some(session.as_str())
            );
            let mut game = Game::new(&mut p, base);
            assert_eq!(game.read_recipe_grid("ladder").unwrap(), before);
            let result = (|| -> Result<(), String> {
                let a = commit_reserved(&mut game, &stage, &before, &three, &entries)?;
                if a.grid != three || a.capacity() != 9 || game.read_recipe_grid("ladder")? != a {
                    return Err("third cell".into());
                }
                game.detached_recipe_materials(&before, stage.header, stage.data, true)?;
                let b = game.save_recipe_grid_in_place(&a, &nine, &all)?;
                if b.grid != nine || game.read_recipe_grid("ladder")? != b {
                    return Err("nine".into());
                }
                let c = game.save_recipe_grid_in_place(&b, &before.grid, &entries[..2])?;
                if c.grid != before.grid
                    || c.capacity() != 9
                    || game.read_recipe_grid("ladder")? != c
                    || c.output != before.output
                {
                    return Err("original materials".into());
                }
                Ok(())
            })();
            let restored = game.restore_recipe_materials(&before);
            if restored.as_ref().ok() == Some(&before) {
                game.poke_bytes(stage.header, &stage.original).unwrap();
            }
            assert_eq!(restored.unwrap(), before);
            assert_eq!(game.peek_bytes(recipe, raw.len()).unwrap(), raw);
            assert_eq!(
                game.peek_bytes(original_start, old_data.len()).unwrap(),
                old_data
            );
            result
        };
        let paused = elapsed.elapsed();
        scratch.retire(&mut p, stage.data, false).unwrap();
        test.unwrap();
        assert_eq!(
            Game::new(&mut p, base).read_recipe_grid("ladder").unwrap(),
            before
        );
        crate::pets::check_item_update(&p).unwrap();
        eprintln!("Live ladder 2 -> 3 -> 9 -> 2, capacity=9 reused; restored identical original recipe, allocation and materials before resume in {paused:?}");
    }

    #[test]
    #[ignore = "Active world required. Check the copy and release of a private ingredient array only. Never write to the selected recipe."]
    fn current_private_round_trip() {
        let mut p = crate::attach_recipe_process(false).unwrap();
        let session = crate::world_session::source(&mut p).unwrap();
        let base = p.base;
        let before = Game::new(&mut p, base).read_recipe_grid("ladder").unwrap();
        available(&p).unwrap();
        let now = std::time::Instant::now();
        let addr = p.allocate_data(SIZE).unwrap();
        let scratch = Scratch {
            session: &session,
            before: &before,
            addr,
            bytes: init(addr, 0).unwrap(),
        };
        let stage = scratch.reserve(&mut p).unwrap();
        Game::new(&mut p, base)
            .validate_recipe_reservation(&before, stage.header, stage.data)
            .unwrap();
        scratch.retire(&mut p, stage.data, false).unwrap();
        crate::pets::check_item_update(&p).unwrap();
        assert_eq!(
            Game::new(&mut p, base).read_recipe_grid("ladder").unwrap(),
            before
        );
        eprintln!("Copied and released isolated 9-cell storage in {:?}; original recipe and update state intact",now.elapsed());
    }
}
