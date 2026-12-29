use super::{item_offsets, Game};
use ctw_memory::MemorySource;

const WORLD_RECIPES: u32 = 0x2C;
const RECIPE_SIZE: u32 = 0xD8;
const STEAM_275_RECIPE_SIZE: u32 = 0x10C;
const RECIPE_NAME: u32 = 0x08;
const MATERIALS: u32 = 0x4C;
const STEAM_275_MATERIALS: u32 = 0x80;
const MATERIAL_SIZE: u32 = 8;
pub const GRID_SIZE: usize = 9;

// Production is a different resource from the recipe name on alternate
// recipes. Resolve its id through the current catalog before exposing a count.
const STEAM_OUTPUT: u32 = 0x98;
pub const MAX_OUTPUT_COUNT: u32 = 1_000_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeOutput {
    index: u32,
    pub item: String,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecipeGrid {
    world: u32,
    address: u32,
    id: u32,
    materials: [u32; 3],
    pub name: String,
    pub grid: [String; GRID_SIZE],
    pub output: Option<RecipeOutput>,
}

#[derive(Debug)]
pub struct RecipeTransferError {
    pub message: String,
    pub staging_reusable: bool,
}

impl From<String> for RecipeTransferError {
    fn from(message: String) -> Self {
        Self {
            message,
            staging_reusable: true,
        }
    }
}

impl RecipeGrid {
    pub fn capacity(&self) -> usize {
        (((self.materials[2] - self.materials[0]) / MATERIAL_SIZE) as usize).min(GRID_SIZE)
    }

    pub fn revision(&self, pid: u32) -> String {
        format!(
            "{}:{:x}:{:x}:{}:{:x?}:{:?}:{}",
            pid,
            self.world,
            self.address,
            self.id,
            self.materials,
            self.output,
            self.grid.join(",")
        )
    }
}

// Current Recipe::Planet is a string at +0x20. Its visibility and
// activation flags are separate from both that string and Ingredients.
const STEAM_275_ENABLED: u32 = 0x57;
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeFlag {
    table: (u32, u32, u32),
    address: u32,
    pub name: String,
    pub enabled: bool,
}
impl RecipeFlag {
    pub fn field(&self) -> u32 {
        self.address + STEAM_275_ENABLED
    }
}
impl<M: MemorySource> Game<'_, M> {
    /// Match the names declared by a single node. A planet-excluded recipe
    /// belongs to the catalog but must never have its local flags edited.
    pub fn technology_recipes(&self, declared: &[String]) -> Result<Vec<RecipeFlag>, String> {
        if declared.is_empty() {
            return Ok(Vec::new());
        }
        if !uses_steam_275_recipe_layout(self.reads.steam) {
            return Err("当前版本没有可确认的科技配方布局".into());
        }
        let table = self.recipe_table()?;
        let (_, begin, end) = table;
        let names: std::collections::BTreeSet<_> = declared
            .iter()
            .map(|v| v.trim().to_ascii_lowercase())
            .collect();
        let sizes: std::collections::BTreeSet<_> = names.iter().map(|s| s.len()).collect();
        let mut matched = false;
        let mut found = std::collections::BTreeSet::new();
        let mut targets = vec![];
        let stride = STEAM_275_RECIPE_SIZE;
        for start in (begin..end).step_by(128 * stride as usize) {
            let stop = start + (end - start).min(128 * stride);
            let data = self
                .peek_bytes(start, (stop - start) as usize)
                .filter(|r| r.len() == (stop - start) as usize)
                .ok_or("本局配方记录不完整")?;
            for (idx, raw) in data.chunks_exact(stride as usize).enumerate() {
                let header = &raw[RECIPE_NAME as usize..RECIPE_NAME as usize + 24];
                let length = u32::from_le_bytes(header[16..20].try_into().unwrap()) as usize;
                if !sizes.contains(&length) {
                    continue;
                }
                let address = start + idx as u32 * stride;
                let name = self.recipe_name_at(address, Some(header), None)?;
                let id = name.to_ascii_lowercase();
                if !names.contains(&id) {
                    continue;
                }
                if raw[0x54..=0x57].iter().any(|b| *b > 1) {
                    return Err(format!("配方 {name} 启用状态异常，请刷新"));
                }
                matched = true;
                if raw[0x54] != 0 || raw[0x55] != 0 {
                    continue;
                }
                if !found.insert(id) {
                    return Err(format!("本局配方 {name} 重名，请刷新"));
                }
                targets.push(RecipeFlag {
                    table,
                    address,
                    name,
                    enabled: raw[STEAM_275_ENABLED as usize] == 1,
                });
            }
        }
        if !matched {
            return Err("当前世界找不到该节点声明的配方".into());
        }
        if self.recipe_table()? != table {
            return Err("科技配方表已经切换".into());
        }
        Ok(targets)
    }
    pub fn verify_technology_recipes(&self, targets: &[RecipeFlag]) -> Result<(), String> {
        if targets.is_empty() {
            return Ok(());
        }
        let table = self.recipe_table()?;
        for row in targets {
            if row.table != table
                || self.recipe_name_at(row.address, None, None)? != row.name
                || !self.peek_bytes(row.address + 0x54, 4).is_some_and(|flags| {
                    flags.len() == 4 && flags[..2] == [0, 0] && flags[3] == u8::from(row.enabled)
                })
            {
                return Err("节点关联的配方、星球限制或启用状态已变化".into());
            }
        }
        Ok(())
    }
}

/// The two 275 builds share the recipe schema, independent of write support.
pub fn uses_steam_275_recipe_layout(build: Option<u32>) -> bool {
    matches!(
        build,
        Some(ctw_memory::STEAM_27501645 | ctw_memory::STEAM_27594712)
    )
}

fn pointer(value: u32) -> bool {
    (0x10000..0xFFF0_0000).contains(&value)
}

impl<M: MemorySource> Game<'_, M> {
    fn recipe_layout(&self) -> (u32, u32, u32) {
        if uses_steam_275_recipe_layout(self.reads.steam) {
            (STEAM_275_RECIPE_SIZE, RECIPE_NAME, STEAM_275_MATERIALS)
        } else {
            (RECIPE_SIZE, RECIPE_NAME, MATERIALS)
        }
    }

    fn recipe_table(&self) -> Result<(u32, u32, u32), String> {
        let (recipe_size, _, _) = self.recipe_layout();
        let world = self.peek_i32(self.base + self.reads.world).unwrap_or(0) as u32;
        if !pointer(world) {
            return Err("当前地图未载入".into());
        }
        let table = self
            .peek_bytes(world + WORLD_RECIPES, 8)
            .ok_or("无法读取当前配方表")?;
        let begin = u32::from_le_bytes(table[..4].try_into().unwrap());
        let end = u32::from_le_bytes(table[4..].try_into().unwrap());
        if !pointer(begin)
            || !pointer(end)
            || end <= begin
            || (end - begin) % recipe_size != 0
            || (end - begin) / recipe_size > 10_000
        {
            return Err("当前配方表不可用".into());
        }
        Ok((world, begin, end))
    }

    fn recipe_resource_name(&self, world: u32, index: u32) -> Option<String> {
        let begin = self.peek_i32(world + item_offsets::ARR_START)? as u32;
        let end = self.peek_i32(world + item_offsets::ARR_END)? as u32;
        if !pointer(begin)
            || !pointer(end)
            || end <= begin
            || self.reads.resource_size == 0
            || (end - begin) % self.reads.resource_size != 0
            || (end - begin) / self.reads.resource_size > item_offsets::MAX_SLOTS
            || index >= (end - begin) / self.reads.resource_size
        {
            return None;
        }
        let slot = begin + index * self.reads.resource_size;
        if self.peek_i32(slot + item_offsets::RESOURCE_ID)? as u32 != index {
            return None;
        }
        let name = self.read_item_name(slot, item_offsets::NAME_EN);
        (!name.is_empty()).then_some(name)
    }

    fn read_material_vector(&self, header: u32) -> Result<[u32; 3], String> {
        let raw = self.peek_bytes(header, 12).ok_or("配方材料向量不可读")?;
        let materials: [u32; 3] = std::array::from_fn(|i| {
            u32::from_le_bytes(raw[i * 4..(i + 1) * 4].try_into().unwrap())
        });
        let [begin, end, limit] = materials;
        if materials != [0, 0, 0]
            && (!materials.into_iter().all(pointer)
                || begin > end
                || end > limit
                || (end - begin) % MATERIAL_SIZE != 0
                || (limit - begin) % MATERIAL_SIZE != 0
                || (end - begin) / MATERIAL_SIZE > GRID_SIZE as u32)
        {
            return Err("配方材料向量无效".into());
        }
        Ok(materials)
    }

    pub fn validate_staging_material_buffer(&self, header: u32) -> Result<(), String> {
        let [begin, end, _] = self.read_material_vector(header)?;
        if end != begin && self.peek_bytes(begin, (end - begin) as usize).is_none() {
            return Err("扩容暂存向量不可读".into());
        }
        Ok(())
    }

    fn read_material_grid(
        &self,
        world: u32,
        [begin, end, _]: [u32; 3],
    ) -> Result<[String; GRID_SIZE], String> {
        let mut grid: [String; GRID_SIZE] = Default::default();
        if end != begin {
            let entries = self
                .peek_bytes(begin, (end - begin) as usize)
                .ok_or("配方材料不可读")?;
            for entry in entries.chunks_exact(MATERIAL_SIZE as usize) {
                let index = u32::from_le_bytes(entry[..4].try_into().unwrap());
                let position = u32::from_le_bytes(entry[4..].try_into().unwrap());
                if !(1..=GRID_SIZE as u32).contains(&position)
                    || !grid[position as usize - 1].is_empty()
                {
                    return Err("配方材料格位无效或重复".into());
                }
                grid[position as usize - 1] = self
                    .recipe_resource_name(world, index)
                    .ok_or_else(|| format!("找不到配方材料资源 #{index}"))?;
            }
        }
        Ok(grid)
    }

    // Recipe::Name is a HashStringBase. Its string starts four bytes after
    // the hash. Preserve the XML spelling: the editor compares IDs exactly.
    fn recipe_name_at(
        &self,
        address: u32,
        cached: Option<&[u8]>,
        wanted: Option<&str>,
    ) -> Result<String, String> {
        if !uses_steam_275_recipe_layout(self.reads.steam) {
            return Ok(self.read_native_string_object(address + RECIPE_NAME, 255));
        }
        let local;
        let header = if let Some(header) = cached {
            header
        } else {
            local = self
                .peek_bytes(address + RECIPE_NAME, 24)
                .ok_or("配方名称不可读")?;
            &local
        };
        let size = u32::from_le_bytes(header[16..20].try_into().unwrap()) as usize;
        // Most long names need no extra read when looking up one recipe.
        if size == 0 || wanted.is_some_and(|name| name.len() != size) {
            return Ok(String::new());
        }
        let capacity = u32::from_le_bytes(header[20..24].try_into().unwrap()) as usize;
        if size > 255 || capacity < size {
            return Err("配方名称长度无效".into());
        }
        let heap;
        let bytes = if capacity <= 15 {
            &header[..size]
        } else {
            let ptr = u32::from_le_bytes(header[..4].try_into().unwrap());
            if !pointer(ptr) {
                return Err("配方名称地址无效".into());
            }
            heap = self.peek_bytes(ptr, size).ok_or("配方名称不可读")?;
            &heap
        };
        let name = std::str::from_utf8(bytes).map_err(|_| "配方名称编码无效")?;
        if name.contains('\0') {
            return Err("配方名称含有无效字符".into());
        }
        Ok(name.trim().to_owned())
    }

    fn recipe_names_in(
        &self,
        begin: u32,
        end: u32,
        wanted: Option<&str>,
    ) -> Result<Vec<(u32, String)>, String> {
        let (stride, name_offset, _) = self.recipe_layout();
        let batch = stride * 128;
        let mut matches = Vec::new();
        for start in (begin..end).step_by(batch as usize) {
            let stop = start + (end - start).min(batch);
            // No cross-request cache. Fall back to individual headers when a
            // recorded source spans multiple regions.
            let rows = if uses_steam_275_recipe_layout(self.reads.steam) {
                self.peek_bytes(start, (stop - start) as usize)
            } else {
                None
            };
            for address in (start..stop).step_by(stride as usize) {
                let offset = (address - start + name_offset) as usize;
                let header = rows.as_ref().map(|data| &data[offset..offset + 24]);
                let name = self.recipe_name_at(address, header, wanted)?;
                if name.is_empty() || wanted.is_some_and(|id| !name.eq_ignore_ascii_case(id)) {
                    continue;
                }
                if wanted.is_some() && !matches.is_empty() {
                    return Err("当前地图存在多个同名配方".into());
                }
                matches.push((address, name));
            }
        }
        Ok(matches)
    }

    fn read_recipe_output(&self, world: u32, address: u32) -> Option<RecipeOutput> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712) {
            return None;
        }
        let at = address.checked_add(STEAM_OUTPUT)?;
        let pair = self.peek_bytes(at, 8)?;
        let index = u32::from_le_bytes(pair.get(..4)?.try_into().ok()?);
        let count = u32::from_le_bytes(pair.get(4..)?.try_into().ok()?);
        if !(1..=MAX_OUTPUT_COUNT).contains(&count) {
            return None;
        }
        let item = self.recipe_resource_name(world, index)?;
        Some(RecipeOutput { index, item, count })
    }

    /// The caller holds the same paused frame for count changes, material
    /// edits (including storage growth) and rollback. Editing the count alone
    /// must not rewrite or grow the ingredient vector.
    pub fn save_recipe_with_output(
        &mut self,
        before: &RecipeGrid,
        quantity: Option<u32>,
        save_materials: impl FnOnce(&mut Self, &RecipeGrid) -> Result<RecipeGrid, String>,
    ) -> Result<RecipeGrid, String> {
        let Some(wanted) = quantity else {
            return save_materials(self, before);
        };
        if !(1..=MAX_OUTPUT_COUNT).contains(&wanted) {
            return Err("每次产出须为 1 至 1,000,000 的整数".into());
        }
        let original = before.output.as_ref().ok_or("当前配方的产物或数量未确认")?;
        if original.count == wanted {
            return save_materials(self, before);
        }
        self.validate_recipe_revision(before)?;
        let at = before
            .address
            .checked_add(STEAM_OUTPUT + 4)
            .ok_or("产出数量字段无效")?;
        let mut staged = before.clone();
        staged.output.as_mut().unwrap().count = wanted;
        let operation = (|| {
            self.mem
                .write(at, &wanted.to_le_bytes())
                .map_err(|e| e.to_string())?;
            self.validate_recipe_revision(&staged)?;
            save_materials(self, &staged)
        })();
        match operation {
            Ok(result) if result.output == staged.output => Ok(result),
            failure => {
                let reason = failure
                    .err()
                    .unwrap_or_else(|| "本局产出数量读回不符".to_owned());
                if self.validate_recipe_identity(before).is_err() {
                    return Err(format!("{reason}。配方已经切换，请刷新核对"));
                }
                let current = self.read_recipe_output(before.world, before.address);
                if current == staged.output {
                    let _ = self.mem.write(at, &original.count.to_le_bytes());
                }
                if self.validate_recipe_revision(before).is_ok() {
                    Err(format!("{reason}。已核对原配方与产出数量"))
                } else {
                    Err(format!("{reason}。未能确认原配方和数量，请刷新核对"))
                }
            }
        }
    }

    fn recipe_grid_at(&self, world: u32, address: u32) -> Result<RecipeGrid, String> {
        let (_, _, materials_offset) = self.recipe_layout();
        let id = self.peek_i32(address).ok_or("配方 ID 不可读")? as u32;
        let name = self.recipe_name_at(address, None, None)?;
        let materials = self.read_material_vector(address + materials_offset)?;
        let grid = self.read_material_grid(world, materials)?;
        if self.read_material_vector(address + materials_offset)? != materials {
            return Err("配方材料向量已变化，请刷新".into());
        }
        Ok(RecipeGrid {
            world,
            address,
            id,
            materials,
            name,
            grid,
            output: self.read_recipe_output(world, address),
        })
    }

    pub fn read_recipe_grid(&self, recipe_name: &str) -> Result<RecipeGrid, String> {
        let wanted = recipe_name.trim();
        if wanted.is_empty() {
            return Err("配方名称为空".into());
        }
        let table = self.recipe_table()?;
        let (world, begin, end) = table;
        let (address, _) = self
            .recipe_names_in(begin, end, Some(wanted))?
            .pop()
            .ok_or("当前地图没有这条配方")?;
        let snapshot = self.recipe_grid_at(world, address)?;
        if self.recipe_table()? != table || !snapshot.name.eq_ignore_ascii_case(wanted) {
            return Err("当前地图或配方表已变化，请刷新".into());
        }
        Ok(snapshot)
    }

    /// Return the names present in the current world's live recipe table.
    ///
    /// The editor uses the local catalog for display, while the write path
    /// must choose a recipe that actually exists in this world. Keeping this
    /// small live enumeration in the game crate also makes the current-build
    /// probe independent of a guessed recipe name.
    pub fn read_recipe_names(&self) -> Result<Vec<String>, String> {
        let table = self.recipe_table()?;
        let (_, begin, end) = table;
        let names = self.recipe_names_in(begin, end, None)?;
        if self.recipe_table()? != table {
            return Err("当前地图或配方表已变化，请刷新".into());
        }
        if names.is_empty() {
            return Err("当前世界没有可用配方".into());
        }
        Ok(names.into_iter().map(|(_, name)| name).collect())
    }

    fn validate_recipe_identity(&self, before: &RecipeGrid) -> Result<(), String> {
        let (recipe_size, _, _) = self.recipe_layout();
        let (world, begin, end) = self.recipe_table()?;
        if world != before.world
            || !(begin..end).contains(&before.address)
            || (before.address - begin) % recipe_size != 0
            || self.peek_i32(before.address) != Some(before.id as i32)
            || self.recipe_name_at(before.address, None, None)? != before.name
        {
            return Err("配方或存档已变化，请重新读取九宫格".into());
        }
        Ok(())
    }

    fn validate_recipe_revision(&self, before: &RecipeGrid) -> Result<(), String> {
        self.validate_recipe_identity(before)?;
        if self.recipe_grid_at(before.world, before.address)? != *before {
            return Err("配方或存档已变化，请重新读取九宫格".into());
        }
        Ok(())
    }

    /// Reject a stale or aliased reservation before filling a single cell.
    pub fn validate_recipe_reservation(
        &self,
        before: &RecipeGrid,
        header: u32,
        data: u32,
    ) -> Result<(), String> {
        self.validate_recipe_revision(before)?;
        let limit = data
            .checked_add(GRID_SIZE as u32 * MATERIAL_SIZE)
            .ok_or("配方预留空间无效")?;
        if self.read_material_vector(header)? != [data, data, limit] {
            return Err("配方预留格失效，请刷新".into());
        }
        self.check_material_ownership(before, header, data, limit)
    }

    /// A released ingredient range may only come from this exact swap. Refuse
    /// ambiguous ownership (including stale headers and shared material data).
    /// This is also checked immediately before the game's array destructor.
    pub fn detached_recipe_materials(
        &self,
        before: &RecipeGrid,
        header: u32,
        fresh: u32,
        transferred: bool,
    ) -> Result<[u32; 3], String> {
        self.validate_recipe_identity(before)?;
        let vector = self.read_material_vector(header)?;
        let [begin, end, limit] = vector;
        let new_end = fresh
            .checked_add(GRID_SIZE as u32 * MATERIAL_SIZE)
            .ok_or("材料区越界")?;
        let current = self.read_material_vector(before.address + self.recipe_layout().2)?;
        if transferred {
            if vector != before.materials || current[0] != fresh || current[2] != new_end {
                return Err("原配方材料归属已变化".into());
            }
        } else if current != before.materials || begin != fresh || limit != new_end || end > limit {
            return Err("临时材料列表未通过复核".into());
        }
        if vector == [0; 3] {
            return Ok(vector);
        }
        if begin == limit || limit - begin > GRID_SIZE as u32 * MATERIAL_SIZE {
            return Err("材料列表大小不符".into());
        }
        self.check_material_ownership(before, header, begin, limit)?;
        Ok(vector)
    }

    fn check_material_ownership(
        &self,
        before: &RecipeGrid,
        header: u32,
        data: u32,
        limit: u32,
    ) -> Result<(), String> {
        let header_end = header.checked_add(12).ok_or("配方预留区无效")?;
        let (world, table, end) = self.recipe_table()?;
        let overlaps =
            |lo: u32, hi: u32| (lo < limit && data < hi) || (lo < header_end && header < hi);
        if world != before.world
            || !pointer(header)
            || !pointer(limit)
            || (header < limit && data < header_end)
            || overlaps(table, end)
            || !pointer(data)
            || limit <= data
        {
            return Err("配方预留格失效，请刷新".into());
        }
        let (stride, _, materials) = self.recipe_layout();
        let raw = self
            .peek_bytes(table, (end - table) as usize)
            .ok_or("无法核对已有配方")?;
        for row in raw.chunks_exact(stride as usize) {
            let k = materials as usize;
            let start = u32::from_le_bytes(row[k..k + 4].try_into().unwrap());
            let cap = u32::from_le_bytes(row[k + 8..k + 12].try_into().unwrap());
            if start < cap && overlaps(start, cap) {
                return Err("配方预留空间已被占用".into());
            }
        }
        Ok(())
    }

    /// Transfer a verified game-allocated material vector to its live recipe.
    /// The caller holds a game pause. The old allocation stays owned by the
    /// staging vector and can be reused by the native recipe queue next time.
    pub fn commit_grown_recipe(
        &mut self,
        before: &RecipeGrid,
        grid: &[String; GRID_SIZE],
        stage_header: u32,
    ) -> Result<RecipeGrid, RecipeTransferError> {
        let (_, _, materials_offset) = self.recipe_layout();
        self.validate_recipe_revision(before)?;
        let header = before.address + materials_offset;
        let staged = self.read_material_vector(stage_header)?;
        let [new_begin, _, new_capacity_end] = staged;
        let [old_begin, _, old_capacity_end] = before.materials;
        if new_begin == 0 || (new_begin < old_capacity_end && old_begin < new_capacity_end) {
            return Err(RecipeTransferError {
                message: "原生扩容没有返回可独立转移的材料空间".into(),
                staging_reusable: false,
            });
        }
        if self.read_material_grid(before.world, staged)? != *grid {
            return Err("原生扩容回读与九宫格不一致，原配方未写入"
                .to_string()
                .into());
        }

        let pack = |header: [u32; 3]| -> Vec<u8> {
            header.into_iter().flat_map(u32::to_le_bytes).collect()
        };
        let operation: Result<RecipeGrid, String> = (|| {
            self.mem
                .write(stage_header, &pack(before.materials))
                .map_err(|err| err.to_string())?;
            self.mem
                .write(header, &pack(staged))
                .map_err(|err| err.to_string())?;
            let after = self.recipe_grid_at(before.world, before.address)?;
            if after.id != before.id
                || after.name != before.name
                || after.output != before.output
                || after.materials != staged
                || after.grid != *grid
                || self.read_material_vector(stage_header)? != before.materials
            {
                return Err("转移后的材料向量读回不一致".into());
            }
            Ok(after)
        })();
        if let Err(error) = operation {
            let original_live = self.validate_recipe_identity(before).is_ok()
                && self.mem.write(header, &pack(before.materials)).is_ok()
                && self.validate_recipe_revision(before).is_ok();
            let original_stage = self.mem.write(stage_header, &pack(staged)).is_ok()
                && self.read_material_vector(stage_header) == Ok(staged);
            let staging_reusable = original_live && original_stage;
            let rollback = if staging_reusable {
                "已恢复原配方"
            } else {
                "未能确认原配方已恢复"
            };
            return Err(RecipeTransferError {
                message: format!("{error}。{rollback}"),
                staging_reusable,
            });
        }
        operation.map_err(RecipeTransferError::from)
    }

    /// Restore the material vector header captured before a temporary growth.
    /// The old allocation is kept by the game, so this operation only swaps the
    /// three header words back and verifies the complete recipe snapshot.
    pub fn restore_recipe_materials(&mut self, before: &RecipeGrid) -> Result<RecipeGrid, String> {
        self.validate_recipe_identity(before)?;
        let (_, _, materials_offset) = self.recipe_layout();
        let header = before.address + materials_offset;
        let bytes: Vec<u8> = before
            .materials
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect();
        self.mem
            .write(header, &bytes)
            .map_err(|error| error.to_string())?;
        let after = self.recipe_grid_at(before.world, before.address)?;
        if after != *before {
            return Err("配方材料向量恢复后读回不一致".into());
        }
        Ok(after)
    }

    /// Caller pauses game updates while validating, writing and rolling back.
    pub fn save_recipe_grid_in_place(
        &mut self,
        before: &RecipeGrid,
        grid: &[String; GRID_SIZE],
        entries: &[(u32, u32)],
    ) -> Result<RecipeGrid, String> {
        let (_, _, materials_offset) = self.recipe_layout();
        self.validate_recipe_revision(before)?;
        let world = before.world;
        if entries.len() > before.capacity() {
            return Err(format!(
                "本局配方已有空间为 {} 格，需要扩容才能增加材料",
                before.capacity()
            ));
        }
        let mut data = Vec::with_capacity(entries.len() * MATERIAL_SIZE as usize);
        let mut resolved: [String; GRID_SIZE] = Default::default();
        for &(index, position) in entries {
            if !(1..=GRID_SIZE as u32).contains(&position)
                || !resolved[position as usize - 1].is_empty()
            {
                return Err("材料格位无效".into());
            }
            resolved[position as usize - 1] = self
                .recipe_resource_name(world, index)
                .ok_or("当前世界的材料资源已变化")?;
            data.extend_from_slice(&index.to_le_bytes());
            data.extend_from_slice(&position.to_le_bytes());
        }
        if resolved != *grid {
            return Err("材料与当前世界的资源 ID 不符，请刷新".into());
        }

        let [start, previous_end, limit] = before.materials;
        let end_field = before.address + materials_offset + 4;
        let old_data = if data.is_empty() {
            Vec::new()
        } else {
            self.peek_bytes(start, data.len())
                .ok_or("无法备份配方材料")?
        };
        let new_end = start + data.len() as u32;
        let operation = (|| {
            if !data.is_empty() {
                self.mem
                    .write(start, &data)
                    .map_err(|err| err.to_string())?;
            }
            self.mem
                .write(end_field, &new_end.to_le_bytes())
                .map_err(|err| err.to_string())?;
            let readback = self.recipe_grid_at(world, before.address)?;
            if readback.id != before.id
                || readback.name != before.name
                || readback.output != before.output
                || readback.grid != *grid
                || readback.materials != [start, new_end, limit]
            {
                return Err("九宫格读回与提交值不一致".into());
            }
            Ok(readback)
        })();
        if let Err(error) = operation {
            // A reused slot or a different allocation no longer belongs to
            // this operation. Do not restore the old bytes into either one.
            if self.validate_recipe_identity(before).is_err()
                || self.peek_i32(end_field - 4) != Some(start as i32)
                || self.peek_i32(end_field + 4) != Some(limit as i32)
            {
                return Err(format!("{error}。配方或材料空间已变化，未能确认配方已回滚"));
            }
            let restored_end = self
                .mem
                .write(end_field, &previous_end.to_le_bytes())
                .is_ok()
                && self.peek_i32(end_field) == Some(previous_end as i32);
            let restored_data = old_data.is_empty()
                || (self.mem.write(start, &old_data).is_ok()
                    && self.peek_bytes(start, old_data.len()) == Some(old_data));
            return Err(format!(
                "{error}。{}",
                if restored_end && restored_data && self.validate_recipe_revision(before).is_ok() {
                    "已回滚原始配方"
                } else {
                    "未能确认配方已回滚"
                }
            ));
        }
        operation
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemError, MockMemory};

    const BASE: u32 = 0x400000;
    const WORLD: u32 = 0x20000;
    const RECIPE: u32 = 0x30000;
    const SLOTS: u32 = 0x40000;
    const BUFFER: u32 = 0x9005_0000;

    fn put(raw: &mut [u8], offset: u32, value: u32) {
        let offset = offset as usize;
        raw[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn string(raw: &mut [u8], offset: u32, value: &str) {
        let start = offset as usize;
        raw[start..start + value.len()].copy_from_slice(value.as_bytes());
        put(raw, offset + 0x10, value.len() as u32);
        put(raw, offset + 0x14, 15);
    }

    fn fixture() -> MockMemory {
        let mut memory = MockMemory::new();
        let mut world = vec![0; 0x38];
        put(&mut world, WORLD_RECIPES, RECIPE);
        put(&mut world, WORLD_RECIPES + 4, RECIPE + RECIPE_SIZE);
        put(&mut world, item_offsets::ARR_START, SLOTS);
        put(
            &mut world,
            item_offsets::ARR_END,
            SLOTS + 2 * item_offsets::SLOT_SIZE,
        );
        let mut recipe = vec![0; RECIPE_SIZE as usize];
        put(&mut recipe, 0, 256);
        string(&mut recipe, RECIPE_NAME, "wooden_axe");
        put(&mut recipe, MATERIALS, BUFFER);
        put(&mut recipe, MATERIALS + 4, BUFFER + MATERIAL_SIZE);
        put(&mut recipe, MATERIALS + 8, BUFFER + 2 * MATERIAL_SIZE);
        let mut slots = vec![0; 2 * item_offsets::SLOT_SIZE as usize];
        for (index, name) in ["wood", "stone"].into_iter().enumerate() {
            let offset = index as u32 * item_offsets::SLOT_SIZE;
            put(&mut slots, offset + item_offsets::RESOURCE_ID, index as u32);
            string(&mut slots, offset + item_offsets::NAME_EN, name);
        }
        let mut materials = vec![0; 16];
        put(&mut materials, 4, 1);
        memory
            .map(BASE + item_offsets::V1_WORLD, WORLD.to_le_bytes().to_vec())
            .map(WORLD, world)
            .map(RECIPE, recipe)
            .map(SLOTS, slots)
            .map(BUFFER, materials);
        memory
    }

    struct SteamRecipes {
        build: u32,
        memory: MockMemory,
        reads: std::cell::Cell<usize>,
        change_on_commit: Option<(u32, u32)>,
    }

    impl MemorySource for SteamRecipes {
        fn read_build(&self) -> Option<u32> {
            Some(self.build)
        }

        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.reads.set(self.reads.get() + 1);
            self.memory.read(addr, len)
        }

        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            self.memory.write(addr, bytes)?;
            if addr == LADDER + 0x84 {
                if let Some((field, value)) = self.change_on_commit.take() {
                    self.memory.write(field, &value.to_le_bytes())?;
                }
            }
            Ok(())
        }
    }

    // Keep the fixture independent of the layout selector. The official ladder
    // recipe uses wood in cells 2 and 5. Its neighbour has a heap-backed ID.
    const LADDER: u32 = RECIPE + 0x10C;
    const LONG_ID: &str = "Rhinoceros_boots";
    const LONG_NAME: u32 = 0x9010_0000;

    fn steam_recipes(build: u32) -> SteamRecipes {
        let world_offset = match build {
            ctw_memory::STEAM_27594712 => 0xeb2650,
            ctw_memory::STEAM_27501645 => 0xeb0ea0,
            _ => unreachable!(),
        };
        let mut world = vec![0; 0x38];
        put(&mut world, 0x1C, SLOTS);
        put(&mut world, 0x20, SLOTS + 2 * 0x298);
        put(&mut world, 0x2C, RECIPE);
        put(&mut world, 0x30, RECIPE + 2 * 0x10C);
        let mut slots = vec![0; 2 * 0x298];
        string(&mut slots, 0x5C, "wood");
        put(&mut slots, 0x298 + 0x50, 1);
        string(&mut slots, 0x298 + 0x5C, "stone");
        let mut rows = vec![0; 2 * 0x10C];
        put(&mut rows, 0x08, LONG_NAME);
        put(&mut rows, 0x18, LONG_ID.len() as u32);
        put(&mut rows, 0x1C, 31);
        let ladder = &mut rows[0x10C..];
        put(ladder, 0, 256);
        string(ladder, 0x08, "ladder");
        ladder[0x4C..0x58].fill(0xA5);
        put(ladder, 0x80, BUFFER);
        put(ladder, 0x84, BUFFER + 16);
        put(ladder, 0x88, BUFFER + 16);
        let mut materials = vec![0; 16];
        put(&mut materials, 4, 2);
        put(&mut materials, 12, 5);
        let mut memory = MockMemory::new();
        memory
            .map(BASE + world_offset, WORLD.to_le_bytes().to_vec())
            .map(WORLD, world)
            .map(RECIPE, rows)
            .map(LONG_NAME, LONG_ID.as_bytes().to_vec())
            .map(SLOTS, slots)
            .map(BUFFER, materials);
        SteamRecipes {
            build,
            memory,
            reads: Default::default(),
            change_on_commit: None,
        }
    }

    #[test]
    fn current_yield_is_independent_from_ingredients_and_bound_to_revision() {
        let mut mem = steam_recipes(ctw_memory::STEAM_27594712);
        mem.write(LADDER + 0x98, &1u32.to_le_bytes()).unwrap();
        mem.write(LADDER + 0x9c, &3u32.to_le_bytes()).unwrap();
        let mut game = Game::new(&mut mem, BASE);
        let entry = game.read_recipe_grid("ladder").unwrap();
        assert_eq!(entry.output.as_ref().unwrap().item, "stone");
        let mut raw = game.peek_bytes(LADDER, 0x10c).unwrap();
        let materials = game.peek_bytes(BUFFER, 16).unwrap();
        for invalid in [0, MAX_OUTPUT_COUNT + 1] {
            assert!(game
                .save_recipe_with_output(&entry, Some(invalid), |_, _| panic!("invalid count"))
                .is_err());
        }
        let saved = game
            .save_recipe_with_output(&entry, Some(12), |_, s| Ok(s.clone()))
            .unwrap();
        put(&mut raw, 0x9c, 12);
        assert_eq!(game.peek_bytes(LADDER, 0x10c).unwrap(), raw);
        assert_eq!(game.peek_bytes(BUFFER, 16).unwrap(), materials);
        assert_eq!(game.read_recipe_grid("ladder").unwrap(), saved);
        assert_ne!(entry.revision(11), saved.revision(11));
        assert!(game
            .save_recipe_with_output(&entry, Some(8), |_, _| panic!("stale"))
            .is_err());
        let mut wanted = saved.grid.clone();
        wanted[1] = "stone".to_owned();
        let changed = game
            .save_recipe_with_output(&saved, Some(2), |g, s| {
                g.save_recipe_grid_in_place(s, &wanted, &[(1, 2), (0, 5)])
            })
            .unwrap();
        assert_eq!(changed.output.as_ref().unwrap().count, 2);
        assert_eq!(changed.grid, wanted);
        let restored = game
            .save_recipe_with_output(&changed, Some(3), |g, s| {
                g.save_recipe_grid_in_place(s, &entry.grid, &[(0, 2), (0, 5)])
            })
            .unwrap();
        assert_eq!(restored, entry);
    }

    #[test]
    fn material_failure_restores_yield_and_unknown_output_is_not_written() {
        let mut mem = steam_recipes(ctw_memory::STEAM_27594712);
        mem.write(LADDER + 0x9c, &4u32.to_le_bytes()).unwrap();
        let mut g = Game::new(&mut mem, BASE);
        let current = g.read_recipe_grid("ladder").unwrap();
        assert!(g
            .save_recipe_with_output(&current, Some(27), |g, s| {
                assert_eq!(s.output.as_ref().unwrap().count, 27);
                g.save_recipe_grid_in_place(s, &s.grid, &[(0, 2), (0, 5), (1, 9)])
            })
            .is_err());
        assert_eq!(g.read_recipe_grid("ladder").unwrap(), current);
        g.mem.write(LADDER + 0x98, &9999u32.to_le_bytes()).unwrap();
        let unknown = g.read_recipe_grid("ladder").unwrap();
        assert!(unknown.output.is_none());
        assert!(g
            .save_recipe_with_output(&unknown, Some(2), |_, _| panic!("missing item"))
            .is_err());
        assert_eq!(g.peek_i32(LADDER + 0x9c), Some(4));
    }

    #[test]
    fn technology_uses_enabled_byte_and_preserves_planet_and_ingredients() {
        for build in [ctw_memory::STEAM_27594712, ctw_memory::STEAM_27501645] {
            let mut m = steam_recipes(build);
            m.write(LADDER + 0x54, &[0, 0, 0, 1]).unwrap();
            m.write(LADDER + 0x20, &[154, 66, 21, 12]).unwrap();
            m.write(RECIPE + 0x54, &[1, 0, 0, 0]).unwrap();
            let mut g = Game::new(&mut m, BASE);
            let before = g.peek_bytes(LADDER, 0x10c).unwrap();
            let rows = g
                .technology_recipes(&["LADDER".into(), LONG_ID.into()])
                .unwrap();
            assert_eq!(rows.len(), 1);
            assert_eq!(rows[0].field(), LADDER + 0x57);
            assert!(rows[0].enabled);
            g.verify_technology_recipes(&rows).unwrap();
            g.mem.write(rows[0].field(), &[0]).unwrap();
            assert!(g.verify_technology_recipes(&rows).is_err());
            let mut expected = before;
            expected[0x57] = 0;
            assert_eq!(g.peek_bytes(LADDER, 0x10c).unwrap(), expected);
            assert_eq!(g.peek_bytes(RECIPE + 0x57, 1).unwrap(), [0]);
            let still = g.technology_recipes(&["ladder".into()]).unwrap();
            assert!(!still[0].enabled);
            g.mem.write(LADDER + 0x57, &[2]).unwrap();
            assert!(g.technology_recipes(&["ladder".into()]).is_err());
            assert!(g.technology_recipes(&["unknown".into()]).is_err());
        }
    }

    #[test]
    fn steam_275_reads_and_edits_the_selected_grid_with_current_resource_stride() {
        for build in [ctw_memory::STEAM_27594712, ctw_memory::STEAM_27501645] {
            let mut memory = steam_recipes(build);
            let mut game = Game::new(&mut memory, BASE);
            let before = game.read_recipe_grid(" LADDER ").unwrap();
            assert_eq!(before.name, "ladder");
            assert_eq!(before.capacity(), 2);
            assert_eq!(before.grid, ["", "wood", "", "", "wood", "", "", "", ""]);
            let mut grid = before.grid.clone();
            grid[1].clear();
            grid[8] = "stone".into();
            let after = game
                .save_recipe_grid_in_place(&before, &grid, &[(0, 5), (1, 9)])
                .unwrap();
            assert_eq!(after.grid, grid);
            assert_eq!(game.read_recipe_grid("ladder").unwrap(), after);
            assert_ne!(before.revision(42), after.revision(42));

            // Changing the count must also change the new vector's end.
            grid[4].clear();
            let smaller = game
                .save_recipe_grid_in_place(&after, &grid, &[(1, 9)])
                .unwrap();
            assert_eq!(game.peek_i32(LADDER + 0x84), Some((BUFFER + 8) as i32));
            assert_eq!(smaller.capacity(), 2);
            assert_eq!(game.read_recipe_grid("ladder").unwrap(), smaller);
            let refilled = game
                .save_recipe_grid_in_place(&smaller, &before.grid, &[(0, 2), (0, 5)])
                .unwrap();
            assert_eq!(refilled, before);
            assert_eq!(game.mem.read(LADDER + 0x4C, 12).unwrap(), [0xA5; 12]);
        }
    }

    #[test]
    fn detached_materials_never_include_a_live_or_shared_vector() {
        for empty in [false, true] {
            let mut mem = steam_recipes(ctw_memory::STEAM_27594712);
            if empty {
                mem.write(LADDER + 0x80, &[0; 12]).unwrap();
            }
            let grid = stage_three(&mut mem.memory);
            mem.write(STAGING + 8, &(GROWN + 72).to_le_bytes()).unwrap();
            let mut game = Game::new(&mut mem, BASE);
            let before = game.read_recipe_grid("ladder").unwrap();
            assert!(game
                .detached_recipe_materials(&before, STAGING, GROWN, false)
                .is_ok());
            assert!(game
                .detached_recipe_materials(&before, LADDER + 0x80, GROWN, false)
                .is_err());
            let grown = game.commit_grown_recipe(&before, &grid, STAGING).unwrap();
            assert_eq!(grown.capacity(), 9);
            assert_eq!(
                game.detached_recipe_materials(&before, STAGING, GROWN, true)
                    .unwrap(),
                before.materials
            );
            assert!(game
                .detached_recipe_materials(&before, STAGING, GROWN, false)
                .is_err());
            if !empty {
                game.mem
                    .write(RECIPE + 0x80, &BUFFER.to_le_bytes())
                    .unwrap();
                game.mem
                    .write(RECIPE + 0x88, &(BUFFER + 8).to_le_bytes())
                    .unwrap();
                assert!(game
                    .detached_recipe_materials(&before, STAGING, GROWN, true)
                    .is_err());
                game.mem.write(RECIPE + 0x80, &[0; 12]).unwrap();
            }
            game.mem
                .write(STAGING + 4, &(BUFFER + 8).to_le_bytes())
                .unwrap();
            assert!(game
                .detached_recipe_materials(&before, STAGING, GROWN, true)
                .is_err());
        }
    }

    #[test]
    fn steam_27594712_checks_capacity_and_round_trips_a_mock_owned_vector() {
        let mut memory = steam_recipes(ctw_memory::STEAM_27594712);
        let grid = stage_three(&mut memory.memory);
        let mut game = Game::new(&mut memory, BASE);
        let before = game.read_recipe_grid("ladder").unwrap();
        let original = game.mem.memory.snapshot();
        assert!(game
            .save_recipe_grid_in_place(&before, &grid, &[(0, 1), (1, 4), (1, 9)])
            .is_err());
        assert_eq!(game.mem.memory.snapshot(), original);

        // This test owns both mock buffers. It does not grant the app an
        // allocator for live growth.
        let grown = game.commit_grown_recipe(&before, &grid, STAGING).unwrap();
        assert_eq!(grown.grid, grid);
        assert_eq!(game.peek_i32(LADDER + 0x80), Some(GROWN as i32));
        assert_eq!(game.read_recipe_grid("ladder").unwrap(), grown);
        assert_eq!(game.restore_recipe_materials(&before).unwrap(), before);
        assert_eq!(game.mem.read(LADDER + 0x4C, 12).unwrap(), [0xA5; 12]);
    }

    #[test]
    fn steam_27594712_rejects_changed_identity_or_capacity_on_readback() {
        for change in [(LADDER, 257), (LADDER + 0x88, BUFFER + 24)] {
            let mut memory = steam_recipes(ctw_memory::STEAM_27594712);
            memory.change_on_commit = Some(change);
            let mut game = Game::new(&mut memory, BASE);
            let before = game.read_recipe_grid("ladder").unwrap();
            let result = game.save_recipe_grid_in_place(&before, &Default::default(), &[]);
            assert!(result.unwrap_err().contains("未能确认"));
        }
    }

    #[test]
    fn steam_27594712_never_restores_into_a_reused_recipe_slot() {
        let mut memory = steam_recipes(ctw_memory::STEAM_27594712);
        let mut game = Game::new(&mut memory, BASE);
        let before = game.read_recipe_grid("ladder").unwrap();
        game.mem.write(LADDER, &257u32.to_le_bytes()).unwrap();
        game.mem.write(LADDER + 0x80, &[0; 12]).unwrap();
        let changed = game.mem.memory.snapshot();
        assert!(game.restore_recipe_materials(&before).is_err());
        assert_eq!(game.mem.memory.snapshot(), changed);
    }

    #[test]
    fn steam_27594712_keeps_xml_case_and_rejects_ambiguous_names() {
        let mut memory = steam_recipes(ctw_memory::STEAM_27594712);
        let game = Game::new(&mut memory, BASE);
        assert_eq!(game.read_recipe_names().unwrap(), [LONG_ID, "ladder"]);
        let recipe = game.read_recipe_grid("rhinoceros_boots").unwrap();
        assert_eq!(recipe.name, LONG_ID);
        assert_eq!(recipe.capacity(), 0);
        let mut duplicate = [0; 24];
        string(&mut duplicate, 0, "LADDER");
        game.mem.write(RECIPE + 8, &duplicate).unwrap();
        assert!(game
            .read_recipe_grid("ladder")
            .unwrap_err()
            .contains("同名"));
    }

    #[test]
    fn steam_27594712_rejects_legacy_table_and_invalid_material_positions() {
        let mut memory = steam_recipes(ctw_memory::STEAM_27594712);
        memory.write(BUFFER + 12, &2u32.to_le_bytes()).unwrap();
        let game = Game::new(&mut memory, BASE);
        assert!(game
            .read_recipe_grid("ladder")
            .unwrap_err()
            .contains("格位"));
        game.mem
            .write(WORLD + 0x30, &(RECIPE + 2 * 0xD8).to_le_bytes())
            .unwrap();
        assert!(game.read_recipe_names().is_err());
    }

    #[test]
    fn steam_27594712_skips_unrelated_heap_names_and_batches_inline_names() {
        let mut memory = steam_recipes(ctw_memory::STEAM_27594712);
        const TABLE: u32 = 0xA010_0000;
        let mut rows = vec![0; 512 * 0x10C];
        for (i, row) in rows.chunks_exact_mut(0x10C).enumerate() {
            string(row, 8, &format!("part_{i}"));
        }
        // Unrelated long names must not require an extra heap read.
        put(&mut rows, 8, 0);
        put(&mut rows, 0x18, 24);
        put(&mut rows, 0x1C, 31);
        let end = TABLE + rows.len() as u32;
        memory.memory.map(TABLE, rows);
        memory.write(WORLD + 0x2C, &TABLE.to_le_bytes()).unwrap();
        memory.write(WORLD + 0x30, &end.to_le_bytes()).unwrap();
        let game = Game::new(&mut memory, BASE);
        assert_eq!(game.read_recipe_grid("part_511").unwrap().name, "part_511");
        assert!(game.mem.reads.get() < 32, "reads: {}", game.mem.reads.get());
    }

    #[test]
    fn saves_sparse_grid_and_can_clear_then_refill_it() {
        let mut memory = fixture();
        let mut game = Game::new(&mut memory, BASE);
        let before = game.read_recipe_grid("wooden_axe").unwrap();
        assert_eq!(before.grid[0], "wood");
        assert_eq!(before.capacity(), 2);
        let mut target: [String; GRID_SIZE] = Default::default();
        target[2] = "stone".into();
        target[8] = "wood".into();
        let updated = game
            .save_recipe_grid_in_place(&before, &target, &[(1, 3), (0, 9)])
            .unwrap();
        assert_eq!(game.read_recipe_grid("wooden_axe").unwrap().grid, target);
        assert_eq!(updated.materials[2], before.materials[2]);
        let empty = Default::default();
        let cleared = game
            .save_recipe_grid_in_place(&updated, &empty, &[])
            .unwrap();
        assert_eq!(cleared.grid, empty);
        assert_eq!(cleared.capacity(), 2);
        assert_eq!(
            game.save_recipe_grid_in_place(&cleared, &target, &[(1, 3), (0, 9)])
                .unwrap()
                .grid,
            target
        );
    }

    #[test]
    fn rejects_capacity_and_stale_snapshot_before_writing() {
        let mut memory = fixture();
        let mut game = Game::new(&mut memory, BASE);
        let before = game.read_recipe_grid("wooden_axe").unwrap();
        let mut too_many = before.grid.clone();
        too_many[1] = "stone".into();
        too_many[2] = "stone".into();
        assert!(game
            .save_recipe_grid_in_place(&before, &too_many, &[(0, 1), (1, 2), (1, 3)])
            .is_err());
        assert_eq!(game.read_recipe_grid("wooden_axe").unwrap(), before);
        game.mem.write(BUFFER + 4, &2u32.to_le_bytes()).unwrap();
        let current = game.read_recipe_grid("wooden_axe").unwrap();
        assert!(game
            .save_recipe_grid_in_place(&before, &Default::default(), &[])
            .is_err());
        assert_eq!(game.read_recipe_grid("wooden_axe").unwrap(), current);
    }

    #[test]
    fn rolls_back_data_when_writing_the_vector_end_fails() {
        struct FailsOnce(MockMemory, bool);

        impl MemorySource for FailsOnce {
            fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
                self.0.read(addr, len)
            }

            fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
                if addr == RECIPE + MATERIALS + 4 && self.1 {
                    self.1 = false;
                    return Err(MemError::Io("injected vector end failure".into()));
                }
                self.0.write(addr, bytes)
            }
        }

        let mut memory = FailsOnce(fixture(), true);
        let mut game = Game::new(&mut memory, BASE);
        let before = game.read_recipe_grid("wooden_axe").unwrap();
        let old_buffer = game.mem.read(BUFFER, 16).unwrap();
        let mut target = before.grid.clone();
        target[6] = "stone".to_string();
        let error = game
            .save_recipe_grid_in_place(&before, &target, &[(0, 1), (1, 7)])
            .unwrap_err();
        assert!(error.contains("已回滚"));
        assert_eq!(game.read_recipe_grid("wooden_axe").unwrap(), before);
        assert_eq!(game.mem.read(BUFFER, 16).unwrap(), old_buffer);
    }

    const STAGING: u32 = 0x50000;
    const GROWN: u32 = 0x60000;

    fn stage_three(memory: &mut MockMemory) -> [String; GRID_SIZE] {
        let mut header = vec![0; 12];
        put(&mut header, 0, GROWN);
        put(&mut header, 4, GROWN + 3 * MATERIAL_SIZE);
        put(&mut header, 8, GROWN + 4 * MATERIAL_SIZE);
        let mut materials = vec![0; 32];
        for (record, (index, position)) in [(0, 1), (1, 4), (1, 9)].into_iter().enumerate() {
            let offset = record as u32 * MATERIAL_SIZE;
            put(&mut materials, offset, index);
            put(&mut materials, offset + 4, position);
        }
        memory.map(STAGING, header).map(GROWN, materials);
        let mut grid: [String; GRID_SIZE] = Default::default();
        grid[0] = "wood".into();
        grid[3] = "stone".into();
        grid[8] = "stone".into();
        grid
    }

    #[test]
    fn transfers_grown_vector_and_preserves_old_allocation_for_reuse() {
        for start_empty in [false, true] {
            let mut memory = fixture();
            if start_empty {
                memory.write(RECIPE + MATERIALS, &[0; 12]).unwrap();
            }
            let grid = stage_three(&mut memory);
            let mut game = Game::new(&mut memory, BASE);
            let before = game.read_recipe_grid("wooden_axe").unwrap();
            let old_buffer = game.mem.read(BUFFER, 16).unwrap();
            let updated = game.commit_grown_recipe(&before, &grid, STAGING).unwrap();
            assert_eq!(updated.grid, grid);
            assert_eq!(updated.capacity(), 4);
            assert_eq!(updated.materials[0], GROWN);
            assert_eq!(
                game.read_material_vector(STAGING).unwrap(),
                before.materials
            );
            assert_eq!(game.mem.read(BUFFER, 16).unwrap(), old_buffer);
        }
    }

    #[test]
    fn rejects_staging_mismatch_and_changed_recipe() {
        let mut memory = fixture();
        let mut grid = stage_three(&mut memory);
        let mut game = Game::new(&mut memory, BASE);
        let before = game.read_recipe_grid("wooden_axe").unwrap();
        let staged = game.read_material_vector(STAGING).unwrap();
        grid[8] = "wood".into();
        let err = game
            .commit_grown_recipe(&before, &grid, STAGING)
            .unwrap_err();
        assert!(err.staging_reusable);
        assert_eq!(game.read_recipe_grid("wooden_axe").unwrap(), before);
        game.mem.write(BUFFER + 4, &2u32.to_le_bytes()).unwrap();
        let changed = game.read_recipe_grid("wooden_axe").unwrap();
        grid[8] = "stone".into();
        assert!(game.commit_grown_recipe(&before, &grid, STAGING).is_err());
        assert_eq!(game.read_recipe_grid("wooden_axe").unwrap(), changed);
        assert_eq!(game.read_material_vector(STAGING).unwrap(), staged);
    }

    #[test]
    fn restores_both_vector_headers_when_growth_commit_fails() {
        struct FailLiveHeaderOnce(MockMemory, bool);

        impl MemorySource for FailLiveHeaderOnce {
            fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
                self.0.read(addr, len)
            }

            fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
                if addr == RECIPE + MATERIALS && self.1 {
                    self.1 = false;
                    self.0.write(addr, &bytes[..4])?;
                    return Err(MemError::Io("partial vector header write".into()));
                }
                self.0.write(addr, bytes)
            }
        }

        let mut memory = fixture();
        let grid = stage_three(&mut memory);
        let mut memory = FailLiveHeaderOnce(memory, true);
        let mut game = Game::new(&mut memory, BASE);
        let before = game.read_recipe_grid("wooden_axe").unwrap();
        let staged = game.read_material_vector(STAGING).unwrap();
        let failure = game
            .commit_grown_recipe(&before, &grid, STAGING)
            .unwrap_err();
        assert!(failure.staging_reusable);
        assert_eq!(game.read_material_vector(STAGING).unwrap(), staged);
        assert_eq!(game.read_recipe_grid("wooden_axe").unwrap(), before);
    }
}
