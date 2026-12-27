//! Private, game-owned ingredient storage shared by the recipe transaction and its tests.
use ctw_game::Game;
use ctw_memory::MemorySource;

#[derive(Debug, PartialEq)]
pub struct Stage {
    pub header: u32,
    pub data: u32,
    pub original: Vec<u8>,
}

fn word(data: &[u8], off: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(off..off + 4)?.try_into().ok()?))
}

pub fn prepare_recipe<M: MemorySource>(
    game: &mut Game<'_, M>,
    stage: &Stage,
    entries: &[(u32, u32)],
) -> Result<(), String> {
    if entries.is_empty()
        || entries.len() > 9
        || game.peek_bytes(stage.header, 12).as_ref() != Some(&stage.original)
        || word(&stage.original, 0) != Some(stage.data)
        || word(&stage.original, 4) != Some(stage.data)
        || word(&stage.original, 8) != stage.data.checked_add(72)
    {
        return Err("配方预留格已变化，请重新读取配方".into());
    }
    let data = entries
        .iter()
        .flat_map(|(id, cell)| [id.to_le_bytes(), cell.to_le_bytes()])
        .flatten()
        .collect::<Vec<_>>();
    game.poke_bytes(stage.data, &data)
        .map_err(|e| e.to_string())?;
    if game.peek_bytes(stage.data, data.len()).as_ref() != Some(&data) {
        return Err("扩容材料未完整写入，原配方未改动".into());
    }
    let end = stage.data + data.len() as u32;
    if game.write_i32(stage.header + 4, end as i32).is_err()
        || game.peek_i32(stage.header + 4) != Some(end as i32)
    {
        release_recipe(game, stage)?;
        return Err("扩容材料数量读回不符，原配方未改动".into());
    }
    Ok(())
}
pub fn release_recipe<M: MemorySource>(
    game: &mut Game<'_, M>,
    stage: &Stage,
) -> Result<(), String> {
    if game.peek_i32(stage.header) != Some(stage.data as i32)
        || game.poke_bytes(stage.header, &stage.original).is_err()
        || game.peek_bytes(stage.header, 12).as_ref() != Some(&stage.original)
    {
        return Err("扩容区恢复未确认，请先核对配方".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
