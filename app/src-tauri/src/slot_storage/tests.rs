use super::*;
use ctw_memory::{LiveProcess, MemError, MockMemory, STEAM_27594712};
const ADDRESS: u32 = 0x10000;
const DATA: u32 = 0x30000;
fn stage() -> Stage {
    let data = DATA + 512;
    Stage {
        header: ADDRESS + 12,
        data,
        original: [data, data, data + 72]
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect(),
    }
}
fn sample() -> Vec<u8> {
    let mut raw: Vec<u8> = [DATA, DATA, DATA + 132]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    raw.extend(stage().original);
    raw
}
#[test]
fn recipe_reservation_checks_owner_before_touching_any_cells() {
    let data = sample();
    let stage = stage();
    let mut mock = MockMemory::new();
    mock.map(ADDRESS, data).map(stage.data, vec![0; 72]);
    let mut game = Game::new(&mut mock, 0);
    prepare_recipe(&mut game, &stage, &[(2, 1), (3, 7), (2, 9)]).unwrap();
    assert_eq!(
        game.peek_i32(stage.header + 4),
        Some(stage.data as i32 + 24)
    );
    assert!(prepare_recipe(&mut game, &stage, &[(1, 1)]).is_err());
    release_recipe(&mut game, &stage).unwrap();
    assert_eq!(game.peek_bytes(stage.header, 12), Some(stage.original));
}

// Read through an immutable handle to the user's game. Every write, including
// rollback, is restricted to the private overlay. Unmapped writes are errors.
struct Mirror<'a> {
    source: &'a LiveProcess,
    changes: MockMemory,
    fail_header: Option<u32>,
}
impl MemorySource for Mirror<'_> {
    fn read_build(&self) -> Option<u32> {
        Some(STEAM_27594712)
    }
    fn read(&self, a: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
        if let Ok(values) = self.changes.read(a, len) {
            return Ok(values);
        }
        self.source.read(a, len)
    }
    fn write(&mut self, a: u32, b: &[u8]) -> ctw_memory::Result<()> {
        if self.fail_header == Some(a) {
            self.fail_header = None;
            self.changes.write(a, &b[..4])?;
            return Err(MemError::Io("模拟提交中断".into()));
        }
        self.changes.write(a, b)
    }
}
fn shadow(p: &LiveProcess) -> Mirror<'_> {
    let mut mem = Mirror {
        source: p,
        changes: MockMemory::new(),
        fail_header: None,
    };
    mem.changes.map(ADDRESS, sample()).map(DATA, vec![0; 1024]);
    mem
}

#[test]
#[ignore = "Needs a loaded world. Only the private mirror is edited."]
fn current_world_private_skill_and_recipe_round_trip() {
    let p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(p.read_only_build(), Some(STEAM_27594712));
    let base = p.base;
    let mut m = shadow(&p);
    let mut game = Game::new(&mut m, base);
    let nodes = crate::psk_resolve_nodes(&mut game).unwrap();
    assert_eq!(nodes.len(), 14);
    let roster = game.read_dwarves(None).unwrap();
    let wanted =
        ctw_game::skill_slots::choices([("archer", 10.), ("cook", 75.25), ("miner", 0.)]).unwrap();
    let mut tested = 0usize;
    for worker in &roster {
        let mut m = shadow(&p);
        let info = worker.address + ctw_game::skill_offsets::V1_VECTOR;
        let h = p.read_bytes(info, 12).unwrap();
        let start = word(&h, 0).unwrap();
        let n = (word(&h, 8).unwrap() - start) as usize;
        if n == 0 {
            continue;
        }
        m.changes
            .map(info, h)
            .map(start, p.read_bytes(start, n).unwrap());
        let mut game = Game::new(&mut m, base);
        let old = game.personal_slots(worker.address).unwrap();
        if old.skills.is_empty() {
            continue;
        }
        let seed = old.example();
        let grown = game
            .save_personal_slots(&old, &wanted, &nodes, seed.as_ref(), Some(ADDRESS))
            .unwrap();
        assert!(grown.matches(&wanted));
        let empty = game
            .save_personal_slots(&grown, &[], &nodes, None, None)
            .unwrap();
        assert!(empty.skills.is_empty());
        let orig = ctw_game::skill_slots::choices(
            old.skills
                .iter()
                .map(|s| (s.id.as_str(), f64::from(s.value))),
        )
        .unwrap();
        let restored = game
            .save_personal_slots(&empty, &orig, &nodes, seed.as_ref(), None)
            .unwrap();
        assert!(restored.matches(&orig));
        tested += 1;
    }
    assert!(tested > 0);
    println!(
        "Mirrored skills: {tested}/{} residents, 14 definitions, three skills / clear / restore",
        roster.len()
    );
    let layout = ctw_game::read_layout::ReadLayout::for_build(p.read_only_build());
    let mut m = shadow(&p);
    let mut game = Game::new(&mut m, base);
    let original = game.read_recipe_grid("ladder").unwrap();
    let revision = original.revision(p.pid);
    let recipe = u32::from_str_radix(revision.split(':').nth(2).unwrap(), 16).unwrap();
    let header = recipe + 0x80;
    let old_header = p.read_bytes(header, 12).unwrap();
    let world = game.peek_i32(base + layout.world).unwrap() as u32;
    let resources = game.peek_i32(world + 0x1c).unwrap() as u32;
    let id = game.peek_i32(word(&old_header, 0).unwrap()).unwrap() as u32;
    assert_eq!(
        game.peek_i32(resources + id * layout.resource_size + 0x50),
        Some(id as i32)
    );
    let source = original.grid.iter().find(|x| !x.is_empty()).unwrap();
    assert!(source.eq_ignore_ascii_case("wood"));
    game.mem.changes.map(header, old_header.clone());
    let stage = stage();
    let nine: [String; 9] = std::array::from_fn(|_| source.clone());
    let entries: Vec<_> = (1..=9).map(|i| (id, i)).collect();
    game.mem.fail_header = Some(header);
    let failed =
        crate::recipe_growth::commit_reserved(&mut game, &stage, &original, &nine, &entries)
            .unwrap_err();
    assert_eq!(original, game.read_recipe_grid("ladder").unwrap());
    assert_eq!(game.peek_bytes(stage.header, 12).unwrap(), stage.original);
    assert!(failed.contains("模拟提交中断"), "{failed}");
    let grown =
        crate::recipe_growth::commit_reserved(&mut game, &stage, &original, &nine, &entries)
            .unwrap();
    assert_eq!(game.read_recipe_grid("ladder").unwrap(), grown);
    assert_eq!(grown.grid, nine);
    let prev = original
        .grid
        .iter()
        .enumerate()
        .filter(|(_, id)| !id.is_empty())
        .map(|(i, _)| (id, (i + 1) as u32))
        .collect::<Vec<_>>();
    let restored = game
        .save_recipe_grid_in_place(&grown, &original.grid, &prev)
        .unwrap();
    assert_eq!(restored.grid, original.grid);
    assert_eq!(restored.capacity(), 9);
    assert_eq!(p.read_bytes(header, 12).unwrap(), old_header);
    println!(
        "Mirrored ladder: {} -> 9 -> {} cells, failed transfer recovered, real header unchanged",
        original.capacity(),
        prev.len()
    );
}

#[test]
#[ignore = "Requires an open world. Send only a freshly read identical skill set and grid."]
fn current_world_unchanged_editor_receipts() {
    use serde_json::{json, Value};
    let roster = crate::read_dwarves();
    assert!(roster.ok && roster.skipped == 0);
    let row = &roster.dwarves[0];
    let info = crate::read_dwarf_skills(row.address.clone());
    assert_eq!(info["slot_edit"], true, "{:?}", info.get("slot_error"));
    assert_eq!(info["catalog"].as_array().unwrap().len(), 14);
    let initial: Vec<Value> = info["skills"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| json!({"id":row["id"],"value":row["value"]}))
        .collect();
    let owner = json!({"pid":roster.pid,"world_session":roster.world_session,"roster_key":roster.roster_key});
    let save = crate::save_dwarf_personal_skill_slots(
        row.address.clone(),
        serde_json::from_value(owner).unwrap(),
        serde_json::from_value(json!(initial)).unwrap(),
        serde_json::from_value(json!(initial)).unwrap(),
        info["slot_revision"].as_str().unwrap().into(),
    );
    assert_eq!(save["ok"], true, "{:?}", save.get("error"));
    assert_eq!(save["changed"], false);
    assert_eq!(save["slot_revision"], info["slot_revision"]);
    let opts = crate::get_dwarf_spawn_options(None);
    assert_eq!(opts["world_session"], info["world_session"]);
    assert_eq!(opts["spawn_skills_enabled"], true);
    assert_eq!(opts["skills"], info["catalog"]);
    assert_eq!(info["growth_mode"], "native");
    assert_eq!(info["slot_limit"], 3);
    assert_eq!(opts["growth_mode"], "native");
    assert_eq!(opts["spawn_skill_limit"], 3);
    assert_eq!(save["slot_capacity"], info["slot_capacity"]);
    assert_eq!(save["expanded"], false);
    let recipe = crate::get_live_recipe_grid("ladder".into());
    assert_eq!(recipe["ok"], true);
    assert_eq!(recipe["world_session"], info["world_session"]);
    // The current game's material IDs are canonical lowercase on this recipe.
    let grid: Vec<String> = serde_json::from_value(recipe["grid"].clone()).unwrap();
    assert!(grid.iter().all(|x| x.is_empty() || x == "wood"));
    let result = crate::save_recipe_grid(
        "ladder".into(),
        grid,
        recipe["output_count"].as_u64().map(|n| n as u32),
        Some(recipe["revision"].as_str().unwrap().into()),
        roster.pid,
        roster.world_session,
    );
    assert_eq!(result["ok"], true, "{:?}", result.get("error"));
    assert_eq!(result["changed"], false);
    assert_eq!(result["revision"], recipe["revision"]);
    println!("Unchanged command receipts: same resident skill set, spawn catalog and ladder grid. No arrival, slot allocation or grid change.");
}

#[test]
#[ignore = "Read the running game and XML, test edits only on a detached private mirror."]
fn current_recipe_quantities_on_private_mirror() {
    let p = LiveProcess::attach(crate::GAME_EXE).unwrap();
    assert_eq!(p.read_only_build(), Some(STEAM_27594712));
    let catalog = crate::get_recipe_editor_catalog();
    let rows = catalog["recipes"].as_array().unwrap();
    let mut count = 0;
    for name in [
        "ladder",
        "torch",
        "plank",
        "nail",
        "stone_wall",
        "glass",
        "ladder_of_planks",
        "rope",
    ] {
        let mut m = shadow(&p);
        let mut game = Game::new(&mut m, p.base);
        let before = game.read_recipe_grid(name).unwrap();
        let output = before.output.as_ref().unwrap();
        let local = rows
            .iter()
            .find(|row| {
                row["id"]
                    .as_str()
                    .is_some_and(|id| id.eq_ignore_ascii_case(name))
            })
            .unwrap();
        assert_eq!(local["output_count"], output.count);
        assert_eq!(local["output"], output.item);
        let at =
            u32::from_str_radix(before.revision(p.pid).split(':').nth(2).unwrap(), 16).unwrap();
        let raw = p.read_bytes(at, 0x10c).unwrap();
        game.mem.changes.map(at, raw.clone());
        let result = game
            .save_recipe_with_output(&before, Some(output.count + 7), |_, r| Ok(r.clone()))
            .unwrap();
        assert_eq!(result, game.read_recipe_grid(name).unwrap());
        assert_eq!(result.grid, before.grid);
        assert_eq!(result.output.as_ref().unwrap().count, output.count + 7);
        let original = game
            .save_recipe_with_output(&result, Some(output.count), |_, r| Ok(r.clone()))
            .unwrap();
        assert_eq!(original, before);
        assert_eq!(game.peek_bytes(at, raw.len()).unwrap(), raw);
        assert_eq!(p.read_bytes(at, raw.len()).unwrap(), raw);
        count += 1;
        if name == "ladder" {
            let id = game
                .peek_i32(game.peek_i32(at + 0x80).unwrap() as u32)
                .unwrap() as u32;
            let material = before.grid.iter().find(|v| !v.is_empty()).unwrap().clone();
            let nine = std::array::from_fn(|_| material.clone());
            let entries: Vec<_> = (1..=9).map(|i| (id, i)).collect();
            let stage = stage();
            game.mem.fail_header = Some(at + 0x80);
            assert!(game
                .save_recipe_with_output(&before, Some(6), |g, r| {
                    crate::recipe_growth::commit_reserved(g, &stage, r, &nine, &entries)
                })
                .is_err());
            assert_eq!(game.read_recipe_grid(name).unwrap(), before);
            let grown = game
                .save_recipe_with_output(&before, Some(6), |g, r| {
                    crate::recipe_growth::commit_reserved(g, &stage, r, &nine, &entries)
                })
                .unwrap();
            assert_eq!(grown, game.read_recipe_grid(name).unwrap());
            assert_eq!(grown.grid, nine);
            assert_eq!(grown.output.as_ref().unwrap().count, 6);
            assert_eq!(p.read_bytes(at, raw.len()).unwrap(), raw);
        }
    }
    println!("XML and live outputs matched {count}; overlay yield restore and ladder + expansion rollback OK. No live writes. Native recipe growth available: {}", crate::recipe_growth::growth_support(&p).is_ok());
}
