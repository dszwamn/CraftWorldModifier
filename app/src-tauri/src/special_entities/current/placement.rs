//! Item placement for the installed 27594712 game. No files or saved script requests.
//! UI inputs are an allowed item key and an in-bounds tile only.
use super::*;

// CraftWorld_steam.pdb for 27594712: World::AddItemInstance(Item*,
// vec2<int> const&, ItemEntity*, int). Recheck the function for every request.
const ADD_ITEM: u32 = 0x8810f0;
const RETURN_OFFSET: usize = 0x858;

fn verify_factory(bytes: &[u8]) -> Checked<()> {
    let abi = inspect_current_add_item_abi(bytes)?;
    if !bytes.starts_with(ADD_ITEM_PREFIX)
        || bytes.get(RETURN_OFFSET..RETURN_OFFSET + 3) != Some(CURRENT_ADD_ITEM_RETURN_SIGNATURE)
        || abi.uses_world_reference_slot
        || abi.stack_cleanup != 16
    {
        return Err("当前游戏的对象创建入口不匹配，未发送请求".into());
    }
    Ok(())
}

pub(crate) fn placement_ready(process: &LiveProcess) -> Checked<()> {
    if process.read_only_build() != Some(STEAM_27594712) {
        return Err("当前版本未匹配直接放置入口".into());
    }
    let entry = checked_address(process.base, ADD_ITEM)?;
    verify_factory(
        &process
            .read_bytes(entry, RETURN_OFFSET + 3)
            .map_err(|_| "当前游戏的物品定义入口不可读")?,
    )?;
    crate::pets::check_item_update(process)
}

pub(crate) fn placement_status(process: Option<&LiveProcess>, world_ready: bool) -> Value {
    let check = process
        .ok_or_else(|| "请先连接游戏".to_owned())
        .and_then(|p| {
            if !world_ready {
                return Err("请先进入已加载的世界".into());
            }
            placement_ready(p)
        });
    json!({"ready":check.is_ok(),"message":check.err().unwrap_or_else(||
        "开启地图编辑后选择对象和落点。点击已有数量可以定位、复制或删除。".into())})
}

/// A typed description returned only by a validated placement. Never deserialize
/// raw object references from a command or a saved preview.
pub(crate) struct ItemInputs {
    pub(crate) world_slot: u32,
    pub(crate) world: u32,
    pub(crate) factory: u32,
    pub(crate) definition: u32,
    pub(crate) col: i32,
    pub(crate) row: i32,
}

/// Created exclusively from a live per-world definition. Never accepts
/// inventory slots, pointers from the UI or an existing instance as an Item.
pub(crate) struct ItemPlacement<'a> {
    pub(super) before: &'a WorldSnapshot,
    pub(super) id: &'a str,
    pub(super) col: i32,
    pub(super) row: i32,
    pub(super) original: [u8; 4],
    pub(super) path: Option<DropPath>,
    dim: MapDimensions,
    definition: u32,
    world_slot: u32,
    factory: u32,
    room: Option<&'a crate::structure_sites::generation::Fixture>,
    recruitment: Option<&'a recruitment::Site>,
}

impl<'a> ItemPlacement<'a> {
    pub(super) fn prepare(
        p: &mut LiveProcess,
        before: &'a WorldSnapshot,
        id: &'a str,
        col: i32,
        row: i32,
    ) -> Checked<Self> {
        check_single(before, id)?;
        Self::from_definition(p, before, id, col, row, None)
    }

    // Separate one-shot authority. Hero statues never enter the generic
    // object palette, copy, batch, or removal policies.
    pub(super) fn recruit(
        p: &mut LiveProcess,
        before: &'a WorldSnapshot,
        site: &'a recruitment::Site,
    ) -> Checked<Self> {
        let mut request = Self::from_definition(
            p,
            before,
            site.statue_id(),
            site.cell.col,
            site.cell.row,
            None,
        )?;
        request.recruitment = Some(site);
        Ok(request)
    }

    // Only an anchor issued by a freshly validated structure layout may
    // request room fixtures. The ordinary item palette remains unchanged.
    pub(super) fn room_anchor(
        p: &mut LiveProcess,
        before: &'a WorldSnapshot,
        anchor: &'a crate::structure_sites::generation::Fixture,
    ) -> Checked<Self> {
        let (id, col, row) = anchor.check(p)?;
        Self::from_definition(p, before, id, col, row, Some(anchor))
    }

    fn cell(
        p: &impl MemorySource,
        dim: MapDimensions,
        before: &WorldSnapshot,
        col: i32,
        row: i32,
        room: Option<&crate::structure_sites::generation::Fixture>,
    ) -> Checked<[u8; 4]> {
        let Some(anchor) = room else {
            return free(p, dim, before, col, row);
        };
        let data = layers(p, dim, col, row)?;
        if !anchor.cell_matches(data, before.rows.iter().filter(|o| occupies(o, col, row))) {
            return Err("结构附属点、原前景或已登记的同格物件有变化".into());
        }
        Ok(data)
    }

    fn from_definition(
        p: &mut LiveProcess,
        before: &'a WorldSnapshot,
        id: &'a str,
        col: i32,
        row: i32,
        room: Option<&'a crate::structure_sites::generation::Fixture>,
    ) -> Checked<Self> {
        placement_ready(p)?;
        let dim = world(p, before)?;
        let original = Self::cell(p, dim, before, col, row, room)?;
        let path = landing(p, dim, before, id, col, row)?;
        let definition = registered_item(p, dim.1, id)?.ok_or("本局未读取到这种物品的唯一定义")?;
        if before.rows.iter().any(|o| {
            o["address"]
                .as_str()
                .and_then(|a| u32::from_str_radix(a.trim_start_matches("0x"), 16).ok())
                == Some(definition)
        }) {
            return Err("物品定义与现有实例冲突".into());
        }
        let layout = ctw_game::read_layout::ReadLayout::for_build(p.read_only_build());
        let world_slot = checked_address(p.base, layout.world)?;
        let factory = checked_address(p.base, ADD_ITEM)?;
        Ok(Self {
            before,
            id,
            col,
            row,
            original,
            path,
            dim,
            definition,
            world_slot,
            factory,
            room,
            recruitment: None,
        })
    }

    // Keep the same visibility rules from preview to receipt, including
    // hidden room anchors when checking a hero site.
    pub(super) fn snapshot(
        &self,
        p: &mut LiveProcess,
        dim: MapDimensions,
    ) -> Checked<WorldSnapshot> {
        if self.recruitment.is_some() {
            recruitment::clear_world(p, dim)
        } else {
            world_snapshot_for(p, dim, self.room.is_some())
        }
    }

    // Re-read after the queue lock has been obtained and while the simulation
    // is stopped, immediately before the one-shot request can be accepted.
    pub(crate) fn recheck(&self, p: &mut LiveProcess) -> Checked<()> {
        if crate::map_write_guard("地图编辑已关闭").is_some() {
            return Err("地图编辑已关闭".into());
        }
        placement_ready(p)?;
        let dim = world(p, self.before)?;
        if dim != self.dim
            || checked_address(p.base, ADD_ITEM)? != self.factory
            || read_u32(p, self.world_slot) != Some(dim.1)
            || registered_item(p, dim.1, self.id)? != Some(self.definition)
        {
            return Err(SWITCHED.into());
        }
        let now = self.snapshot(p, dim)?;
        validate_spawn_state(self.before, &now, &[])?;
        if let Some(site) = self.recruitment {
            if (self.id, self.col, self.row) != (site.statue_id(), site.cell.col, site.cell.row) {
                return Err("本次英雄和雕像不匹配".into());
            }
            site.recheck(p, &now)?;
        }
        if Self::cell(p, dim, &now, self.col, self.row, self.room)? != self.original
            || landing(p, dim, &now, self.id, self.col, self.row)? != self.path
        {
            return Err("目标格或下落路径发生变化，未提交".into());
        }
        Ok(())
    }

    pub(crate) fn inputs(&self) -> ItemInputs {
        ItemInputs {
            world_slot: self.world_slot,
            world: self.dim.1,
            factory: self.factory,
            definition: self.definition,
            col: self.col,
            row: self.row,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrong_entry_layout_is_never_published() {
        let mut sample = vec![0x90; RETURN_OFFSET + 3];
        sample[..ADD_ITEM_PREFIX.len()].copy_from_slice(ADD_ITEM_PREFIX);
        sample[0x2d..0x2d + CURRENT_ADD_ITEM_BODY_SIGNATURE.len()]
            .copy_from_slice(CURRENT_ADD_ITEM_BODY_SIGNATURE);
        sample[RETURN_OFFSET..].copy_from_slice(CURRENT_ADD_ITEM_RETURN_SIGNATURE);
        verify_factory(&sample).unwrap();
        for at in [0, 0x2d, 0x39, RETURN_OFFSET + 1] {
            let mut bad = sample.clone();
            bad[at] ^= 1;
            assert!(verify_factory(&bad).is_err());
        }
        assert!(verify_factory(&sample[..RETURN_OFFSET]).is_err());
        sample[0x200..0x203].copy_from_slice(CURRENT_ADD_ITEM_RETURN_SIGNATURE);
        assert!(verify_factory(&sample).is_err());
    }
}
