use super::{valid_runtime_pointer, Game};
use ctw_memory::MemorySource;
use std::collections::HashSet;

const MANAGER_RVA: u32 = 0xDC3610;
const STEAM_275_MANAGER_RVA: u32 = 0xE8F550;
// Steam 27594712. Singleton, GameObjectManager and MPortal::GameObject.
const CURRENT_MANAGER: u32 = 0xE90548;
const CURRENT_MANAGER_TYPE: u32 = 0xC5EB74;
const CURRENT_PORTAL_TYPE: u32 = 0xC71690;
const REMOVED: usize = 0xDC;
const GAME_OBJECTS: u32 = 0x18;
const MAX_OBJECTS: u32 = 50_000;
const PORTAL_VTABLE_RVA: u32 = 0xBC1708;
// Steam 27501645 current portal objects use the relocated vtable at
// module+0xC70680.  The previous 0xC60640 value was one section behind the
// live object and caused an otherwise valid active portal to be rejected.
const STEAM_275_PORTAL_VTABLE_RVA: u32 = 0xC70680;
// The live Steam 27501645 portal object ends at NEED_CLOSE + 4. Reading past
// 0x1C8 crosses into an unrelated or unmapped region and makes a valid portal
// look unreadable to the scanner.
const PORTAL_SIZE: usize = 0x1C8;
const SIGNATURE_X: u32 = 0x184;
const SIGNATURE_Y: u32 = 0x188;
const PORTAL_KIND: u32 = 0x18C;
const TIMER: u32 = 0x1C0;
const NEED_CLOSE: u32 = 0x1C4;
// Destroyed objects can remain in GameObjectManager until the next cleanup
// pass. They may still carry the portal vtable and cached timer, so exclude
// them before exposing a row to the application.
const DESTROYED: usize = 0xA6;
const MAX_ACTIVE_TIMER: f32 = 36_000.0;

fn valid_active_timer(timer: f32) -> bool {
    timer.is_finite() && timer > 0.01 && timer <= MAX_ACTIVE_TIMER
}

/// A list can be compacted on every game tick. Transform::id identifies
/// the actual instance across moves, unlike a slot in GameObjectManager.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortalIdentity {
    pub serial: u32,
    pub col: i32,
    pub row: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PortalRow {
    pub identity: Option<PortalIdentity>,
    pub entry: u32,
    pub object: u32,
    pub timer: f32,
    pub need_close: u32,
}

fn decode_array_header(bytes: &[u8]) -> Result<(u32, u32, u32), String> {
    if bytes.len() != 12 {
        return Err("GameObjectManager 对象数组头长度无效".into());
    }
    let read = |offset: usize| {
        u32::from_le_bytes(
            bytes[offset..offset + 4]
                .try_into()
                .expect("bounded array header"),
        )
    };
    Ok((read(0), read(4), read(8)))
}

fn valid_array(begin: u32, end: u32, capacity: u32) -> Result<u32, String> {
    if begin == 0 && end == 0 && capacity == 0 {
        return Ok(0);
    }
    if !valid_runtime_pointer(begin as i32)
        || !valid_runtime_pointer(end as i32)
        || !valid_runtime_pointer(capacity as i32)
        || end < begin
        || capacity < end
        || (begin | end | capacity) & 3 != 0
    {
        return Err("GameObjectManager 对象数组边界无效".into());
    }
    let count = (end - begin) / 4;
    if count > MAX_OBJECTS || (capacity - begin) / 4 > MAX_OBJECTS {
        return Err("GameObjectManager 对象数量异常".into());
    }
    Ok(count)
}

impl<M: MemorySource> Game<'_, M> {
    fn portal_layout(&self) -> Result<(u32, u32), String> {
        match self.reads.steam {
            Some(ctw_memory::STEAM_27313933) | Some(ctw_memory::STEAM_27408575) => {
                Ok((0xE7DEB0, self.base.wrapping_add(PORTAL_VTABLE_RVA)))
            }
            Some(ctw_memory::STEAM_27501645) => Ok((
                STEAM_275_MANAGER_RVA,
                self.base.wrapping_add(STEAM_275_PORTAL_VTABLE_RVA),
            )),
            Some(ctw_memory::STEAM_27594712) => Ok((
                CURRENT_MANAGER,
                self.base
                    .checked_add(CURRENT_PORTAL_TYPE)
                    .ok_or("魔法门类型地址无效")?,
            )),
            Some(build) => Err(format!(
                "Steam 构建 {build} 尚未完成魔法门布局核对，拒绝使用其他版本地址"
            )),
            None => Ok((MANAGER_RVA, self.base.wrapping_add(PORTAL_VTABLE_RVA))),
        }
    }

    fn portal_vtable(&self) -> Result<u32, String> {
        self.portal_layout().map(|(_, vtable)| vtable)
    }

    fn portal_identity(&self, object: u32) -> Result<Option<PortalIdentity>, String> {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712) {
            return Ok(None);
        }
        let transform = self
            .peek_i32(object + 0x28)
            .filter(|v| valid_runtime_pointer(*v))
            .ok_or("魔法门位置信息无效")? as u32;
        let serial = self
            .peek_i32(transform + 0x7c)
            .filter(|id| *id != 0 && *id != -1)
            .ok_or("魔法门编号未就绪")? as u32;
        if self.peek_i32(transform + 4) != Some(object as i32) {
            return Err("魔法门位置归属已变化，请刷新".into());
        }
        let col = self
            .peek_i32(transform + 0x24)
            .ok_or("魔法门横坐标不可读")?;
        let row = self
            .peek_i32(transform + 0x28)
            .ok_or("魔法门纵坐标不可读")?;
        Ok(Some(PortalIdentity { serial, col, row }))
    }

    fn linked_portals(&self, object: u32) -> Option<Vec<u32>> {
        // MPortal::m_secondPortals is a vector of object pointers.
        let data = self.peek_bytes(object.checked_add(0x1d4)?, 12)?;
        let (start, end, limit) = decode_array_header(&data).ok()?;
        let count = valid_array(start, end, limit).ok()?;
        if !(1..=256).contains(&count) {
            return None;
        }
        let refs = self.peek_bytes(start, count as usize * 4)?;
        if refs.len() != count as usize * 4 {
            return None;
        }
        Some(
            refs.chunks_exact(4)
                .map(|v| u32::from_le_bytes(v.try_into().unwrap()))
                .collect(),
        )
    }

    /// The first cast can create a companion next to the home gate (or a
    /// temporary warehouse). Neither m_warehousePortalFlag nor the timer
    /// reliably identifies it. Require a reciprocal link to the immediately
    /// preceding portal instance. Keep ambiguous cases visible.
    pub fn is_return_endpoint(&self, portal: &PortalRow) -> bool {
        if self.reads.steam != Some(ctw_memory::STEAM_27594712) {
            return false;
        }
        let Some(id) = portal.identity else {
            return false;
        };
        let Some(world) = self
            .peek_i32(self.base.wrapping_add(self.reads.world))
            .filter(|v| valid_runtime_pointer(*v))
        else {
            return false;
        };
        if self.peek_i32(portal.object + 0x6c) != Some(world) {
            return false;
        }
        let near = |address: u32| {
            matches!((self.peek_i32(address),self.peek_i32(address+4)), (Some(x),Some(y))
            if x>=0 && y>=0 && id.col.abs_diff(x)<=2 && id.row.abs_diff(y)<=2)
        };
        let home = near(world as u32 + 0x38);
        let temporary = || {
            self.peek_i32(self.base.wrapping_add(0xE90E80))
                .filter(|p| valid_runtime_pointer(*p))
                .and_then(|p| self.peek_i32(p as u32 + 0x28))
                .filter(|p| valid_runtime_pointer(*p))
                .is_some_and(|t| near(t as u32 + 0x24))
        };
        if !home && !temporary() {
            return false;
        }
        let Some(links) = self.linked_portals(portal.object) else {
            return false;
        };
        links.into_iter().any(|peer| {
            if peer == portal.object
                || !valid_runtime_pointer(peer as i32)
                || self.peek_i32(peer) != Some(self.base.wrapping_add(CURRENT_PORTAL_TYPE) as i32)
                || self.peek_i32(peer + 0x6c) != Some(world)
            {
                return false;
            }
            let Ok(Some(source)) = self.portal_identity(peer) else {
                return false;
            };
            source.serial.checked_add(1) == Some(id.serial)
                && (source.col, source.row) != (id.col, id.row)
                && self
                    .linked_portals(peer)
                    .is_some_and(|back| back.contains(&portal.object))
        })
    }

    /// 通过当前版本的 GameObjectManager 只读枚举活动魔法门。
    pub fn scan_magic_portals(&self) -> Result<Vec<PortalRow>, String> {
        let (manager_rva, portal_vtable) = self.portal_layout()?;
        let manager = self
            .peek_i32(self.base.wrapping_add(manager_rva))
            .unwrap_or(0) as u32;
        if !valid_runtime_pointer(manager as i32) {
            return Err("GameObjectManager 尚未加载".into());
        }

        let current = self.reads.steam == Some(ctw_memory::STEAM_27594712);
        if current
            && self.peek_i32(manager).map(|p| p as u32)
                != self.base.checked_add(CURRENT_MANAGER_TYPE)
        {
            return Err("当前游戏对象管理器与魔法门布局不匹配".into());
        }
        let header = self
            .peek_bytes(
                manager
                    .checked_add(GAME_OBJECTS)
                    .ok_or("对象数组地址溢出")?,
                12,
            )
            .ok_or("GameObjectManager 对象数组不可读")?;
        let (begin, end, capacity) = decode_array_header(&header)?;
        let count = valid_array(begin, end, capacity)?;
        let mut seen = HashSet::new();
        let mut portals = Vec::new();

        let entries = if count == 0 {
            Vec::new()
        } else {
            self.peek_bytes(begin, count as usize * 4)
                .filter(|b| b.len() == count as usize * 4)
                .ok_or("魔法门对象列表不可读，请刷新")?
        };
        for index in 0..count {
            let entry = begin
                .checked_add(index.checked_mul(4).ok_or("对象数组偏移溢出")?)
                .ok_or("对象数组地址溢出")?;
            let offset = index as usize * 4;
            let object = u32::from_le_bytes(entries[offset..offset + 4].try_into().unwrap());
            if !valid_runtime_pointer(object as i32) || !seen.insert(object) {
                continue;
            }
            if self.peek_i32(object).map(|v| v as u32) != Some(portal_vtable) {
                continue;
            }
            let snapshot = self
                .peek_bytes(object, PORTAL_SIZE)
                .filter(|s| s.len() == PORTAL_SIZE)
                .ok_or("魔法门对象不完整，请刷新")?;
            if snapshot[DESTROYED] != 0
                || (current && (snapshot[REMOVED] != 0 || snapshot[NEED_CLOSE as usize] != 0))
            {
                continue;
            }
            let read_u32 = |offset: usize| {
                u32::from_le_bytes(
                    snapshot[offset..offset + 4]
                        .try_into()
                        .expect("bounded portal field"),
                )
            };
            let read_f32 = |offset: usize| f32::from_bits(read_u32(offset));
            if read_u32(0) != portal_vtable {
                continue;
            }
            let signature_x = read_f32(SIGNATURE_X as usize);
            let signature_y = read_f32(SIGNATURE_Y as usize);
            let timer = read_f32(TIMER as usize);
            let kind = read_u32(PORTAL_KIND as usize);
            // The current object stores this lifecycle flag as one byte. The
            // following bytes belong to the next field, so reading a u32 here
            // turns a valid active portal into a stale-looking row.
            let need_close = snapshot[NEED_CLOSE as usize] as u32;

            if !signature_x.is_finite()
                || !signature_y.is_finite()
                || (signature_x - 100.0).abs() > 0.001
                || (signature_y - 200.0).abs() > 0.001
                || kind & 0xFF != 1
                || !valid_active_timer(timer)
            {
                continue;
            }

            portals.push(PortalRow {
                identity: self.portal_identity(object)?,
                entry,
                object,
                timer,
                need_close,
            });
        }
        if self.peek_i32(self.base.wrapping_add(manager_rva)) != Some(manager as i32)
            || self.peek_bytes(manager + GAME_OBJECTS, 12).as_deref() != Some(header.as_slice())
            || portals
                .iter()
                .any(|portal| self.peek_i32(portal.entry) != Some(portal.object as i32))
        {
            return Err("魔法门列表发生变化，请刷新".into());
        }
        portals.sort_by_key(|portal| (portal.identity.map(|id| id.serial), portal.object));
        Ok(portals)
    }

    fn active_portal_at(&self, entry: u32, object: u32) -> Result<PortalRow, String> {
        self.scan_magic_portals()?
            .into_iter()
            .find(|portal| {
                portal.entry == entry && portal.object == object && portal.need_close == 0
            })
            .ok_or_else(|| "传送门对象或管理器槽位已变化，请刷新列表".into())
    }

    /// 写入已扫描确认的活动魔法门倒计时，并验证对象仍保持相同签名。
    pub fn write_magic_portal_timer(
        &mut self,
        object: u32,
        seconds: f32,
    ) -> Result<(f32, f32), String> {
        if !seconds.is_finite() || !(1.0..=MAX_ACTIVE_TIMER).contains(&seconds) {
            return Err("时间必须是不小于 1 秒的有效数字".into());
        }
        let portal = self
            .scan_magic_portals()?
            .into_iter()
            .find(|portal| portal.object == object)
            .ok_or("传送门已消失，请刷新")?;
        self.write_magic_portal_timer_at(portal.entry, object, seconds)
    }

    /// 写入前同时确认对象地址和 GameObjectManager 槽位仍对应同一个活动门。
    pub fn write_magic_portal_timer_at(
        &mut self,
        entry: u32,
        object: u32,
        seconds: f32,
    ) -> Result<(f32, f32), String> {
        if !seconds.is_finite() || !(1.0..=MAX_ACTIVE_TIMER).contains(&seconds) {
            return Err("时间必须是不小于 1 秒的有效数字".into());
        }
        let portal = self.active_portal_at(entry, object)?;
        let snapshot = self
            .peek_bytes(object, PORTAL_SIZE)
            .ok_or("传送门对象不可读")?;
        let portal_vtable = self.portal_vtable()?;
        let read_u32 = |offset: usize| {
            u32::from_le_bytes(
                snapshot[offset..offset + 4]
                    .try_into()
                    .expect("bounded portal field"),
            )
        };
        let signature_x = f32::from_bits(read_u32(SIGNATURE_X as usize));
        let signature_y = f32::from_bits(read_u32(SIGNATURE_Y as usize));
        let kind = read_u32(PORTAL_KIND as usize);
        let before = f32::from_bits(read_u32(TIMER as usize));
        if read_u32(0) != portal_vtable
            || self.peek_i32(entry) != Some(object as i32)
            || self.portal_identity(object)? != portal.identity
            || snapshot[DESTROYED] != 0
            || (self.reads.steam == Some(ctw_memory::STEAM_27594712) && snapshot[REMOVED] != 0)
            || !signature_x.is_finite()
            || !signature_y.is_finite()
            || (signature_x - 100.0).abs() > 0.001
            || (signature_y - 200.0).abs() > 0.001
            || kind & 0xFF != 1
            || !valid_active_timer(before)
            || snapshot[NEED_CLOSE as usize] != 0
        {
            return Err("传送门对象在写入前已变化，未执行修改".into());
        }

        let address = object.checked_add(TIMER).ok_or("倒计时地址溢出")?;
        self.mem
            .write(address, &seconds.to_le_bytes())
            .map_err(|error| format!("传送门倒计时写入失败：{error}"))?;
        let after = self.peek_f32(address).unwrap_or(f32::NAN);
        if !after.is_finite() || (after - seconds).abs() > 0.05 {
            let rollback = self.mem.write(address, &before.to_le_bytes());
            return Err(match rollback {
                Ok(()) => "传送门倒计时读回不一致，已恢复原值".into(),
                Err(error) => format!("传送门倒计时读回不一致，且恢复失败：{error}"),
            });
        }
        let still_active = self.peek_bytes(object, PORTAL_SIZE).is_some_and(|current| {
            let read = |offset: usize| {
                u32::from_le_bytes(
                    current[offset..offset + 4]
                        .try_into()
                        .expect("bounded portal field"),
                )
            };
            read(0) == portal_vtable
                && (f32::from_bits(read(SIGNATURE_X as usize)) - 100.0).abs() <= 0.001
                && (f32::from_bits(read(SIGNATURE_Y as usize)) - 200.0).abs() <= 0.001
                && read(PORTAL_KIND as usize) & 0xFF == 1
                && valid_active_timer(f32::from_bits(read(TIMER as usize)))
                && current[NEED_CLOSE as usize] == 0
        });
        if !still_active {
            let rollback = self.mem.write(address, &before.to_le_bytes());
            return Err(match rollback {
                Ok(()) => "写入后传送门对象已变化，已恢复原倒计时".into(),
                Err(error) => format!("写入后传送门对象已变化，且恢复失败：{error}"),
            });
        }
        Ok((portal.timer, after))
    }

    /// 请求游戏关闭一个活动魔法门；对象生命周期仍由游戏自己的更新循环处理。
    pub fn close_magic_portal(&mut self, object: u32) -> Result<f32, String> {
        let portal = self
            .scan_magic_portals()?
            .into_iter()
            .find(|portal| portal.object == object)
            .ok_or("传送门已消失，请刷新")?;
        self.close_magic_portal_at(portal.entry, object)
    }

    /// 关闭前同时确认对象地址和 GameObjectManager 槽位仍对应同一个活动门。
    pub fn close_magic_portal_at(&mut self, entry: u32, object: u32) -> Result<f32, String> {
        let portal = self.active_portal_at(entry, object)?;
        let snapshot = self
            .peek_bytes(object, PORTAL_SIZE)
            .ok_or("传送门对象不可读")?;
        let read_u32 = |offset: usize| {
            u32::from_le_bytes(
                snapshot[offset..offset + 4]
                    .try_into()
                    .expect("bounded portal field"),
            )
        };
        let signature_x = f32::from_bits(read_u32(SIGNATURE_X as usize));
        let signature_y = f32::from_bits(read_u32(SIGNATURE_Y as usize));
        let before = f32::from_bits(read_u32(TIMER as usize));
        if read_u32(0) != self.portal_vtable()?
            || self.peek_i32(entry) != Some(object as i32)
            || self.portal_identity(object)? != portal.identity
            || snapshot[DESTROYED] != 0
            || (self.reads.steam == Some(ctw_memory::STEAM_27594712) && snapshot[REMOVED] != 0)
            || !signature_x.is_finite()
            || !signature_y.is_finite()
            || (signature_x - 100.0).abs() > 0.001
            || (signature_y - 200.0).abs() > 0.001
            || read_u32(PORTAL_KIND as usize) & 0xFF != 1
            || !valid_active_timer(before)
            || snapshot[NEED_CLOSE as usize] != 0
        {
            return Err("传送门对象在关闭前已变化，未执行修改".into());
        }

        let address = object.checked_add(TIMER).ok_or("倒计时地址溢出")?;
        self.mem
            .write(address, &0.0f32.to_le_bytes())
            .map_err(|error| format!("传送门关闭写入失败：{error}"))?;
        let after = self.peek_f32(address).unwrap_or(f32::NAN);
        if !after.is_finite() || after.abs() > 0.05 {
            let rollback = self.mem.write(address, &before.to_le_bytes());
            return Err(match rollback {
                Ok(()) => "传送门关闭读回不一致，已恢复原倒计时".into(),
                Err(error) => format!("传送门关闭读回不一致，且恢复失败：{error}"),
            });
        }
        Ok(portal.timer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemorySource, MockMemory};

    const BASE: u32 = 0x400000;
    const MANAGER: u32 = 0x20000;
    const ENTRIES: u32 = 0x30000;
    const PORTAL: u32 = 0x40000;
    const OTHER: u32 = 0x50000;

    fn put_u32(bytes: &mut [u8], offset: usize, value: u32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn put_f32(bytes: &mut [u8], offset: usize, value: f32) {
        bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    }

    fn fixture_with(manager_rva: u32, portal_vtable_rva: u32) -> MockMemory {
        let mut memory = MockMemory::new();
        let mut root = vec![0; 12];
        put_u32(&mut root, 0, ENTRIES);
        put_u32(&mut root, 4, ENTRIES + 12);
        put_u32(&mut root, 8, ENTRIES + 12);
        let mut entries = vec![0; 12];
        put_u32(&mut entries, 0, PORTAL);
        put_u32(&mut entries, 4, OTHER);
        put_u32(&mut entries, 8, PORTAL);
        let mut portal = vec![0; PORTAL_SIZE];
        put_u32(&mut portal, 0, BASE + portal_vtable_rva);
        put_f32(&mut portal, SIGNATURE_X as usize, 100.0);
        put_f32(&mut portal, SIGNATURE_Y as usize, 200.0);
        put_u32(&mut portal, PORTAL_KIND as usize, 1);
        put_f32(&mut portal, TIMER as usize, 123.5);
        let mut other = vec![0; PORTAL_SIZE];
        put_u32(&mut other, 0, BASE + 0xABCDEF);

        memory
            .map(BASE + manager_rva, MANAGER.to_le_bytes().to_vec())
            .map(MANAGER + GAME_OBJECTS, root)
            .map(ENTRIES, entries)
            .map(PORTAL, portal)
            .map(OTHER, other);
        memory
    }

    fn fixture() -> MockMemory {
        fixture_with(MANAGER_RVA, PORTAL_VTABLE_RVA)
    }

    struct BuildMemory {
        inner: MockMemory,
        build: Option<u32>,
    }

    impl MemorySource for BuildMemory {
        fn read_build(&self) -> Option<u32> {
            self.build
        }

        fn read(&self, address: u32, length: usize) -> ctw_memory::Result<Vec<u8>> {
            self.inner.read(address, length)
        }

        fn write(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            self.inner.write(address, bytes)
        }
    }

    #[test]
    fn scans_only_active_typed_magic_portals_and_deduplicates_entries() {
        let mut memory = fixture();
        let game = Game::new(&mut memory, BASE);
        let portals = game.scan_magic_portals().unwrap();

        assert_eq!(
            portals,
            vec![PortalRow {
                identity: None,
                entry: ENTRIES,
                object: PORTAL,
                timer: 123.5,
                need_close: 0,
            }]
        );
    }

    #[test]
    fn steam_27501645_selects_its_manager_and_portal_vtable() {
        let memory = BuildMemory {
            inner: fixture_with(STEAM_275_MANAGER_RVA, STEAM_275_PORTAL_VTABLE_RVA),
            build: Some(ctw_memory::STEAM_27501645),
        };
        let mut memory = memory;
        let game = Game::new(&mut memory, BASE);

        let (manager, vtable) = game.portal_layout().unwrap();
        assert_eq!(manager, STEAM_275_MANAGER_RVA);
        assert_eq!(vtable, BASE + STEAM_275_PORTAL_VTABLE_RVA);
        assert_eq!(game.scan_magic_portals().unwrap().len(), 1);
    }

    fn current_fixture() -> BuildMemory {
        let mut inner = fixture_with(CURRENT_MANAGER, CURRENT_PORTAL_TYPE);
        let transform = 0x62000u32;
        inner
            .write(PORTAL + 0x28, &transform.to_le_bytes())
            .unwrap();
        let mut fields = vec![0; 0x84];
        for (off, v) in [(4, PORTAL), (0x24, 21), (0x28, 37), (0x7c, 186123)] {
            put_u32(&mut fields, off, v);
        }
        inner.map(transform, fields);
        inner.map(
            MANAGER,
            (BASE + CURRENT_MANAGER_TYPE).to_le_bytes().to_vec(),
        );
        BuildMemory {
            inner,
            build: Some(ctw_memory::STEAM_27594712),
        }
    }

    #[test]
    fn current_steam_portal_survives_short_timer_and_edits_only_the_selected_row() {
        let mut memory = current_fixture();
        memory
            .write(PORTAL + TIMER, &0.75f32.to_le_bytes())
            .unwrap();
        let mut game = Game::new(&mut memory, BASE);
        let list = game.scan_magic_portals().unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].timer, 0.75);
        assert_eq!(
            list[0].identity,
            Some(PortalIdentity {
                serial: 186123,
                col: 21,
                row: 37
            })
        );
        assert!(game
            .write_magic_portal_timer_at(ENTRIES + 4, PORTAL, 300.)
            .is_err());
        assert_eq!(
            game.write_magic_portal_timer_at(ENTRIES, PORTAL, 300.)
                .unwrap(),
            (0.75, 300.)
        );
        assert_eq!(game.close_magic_portal_at(ENTRIES, PORTAL).unwrap(), 300.);
        assert!(game.scan_magic_portals().unwrap().is_empty());
    }

    #[test]
    fn return_endpoint_requires_home_position_consecutive_instances_and_both_links() {
        let mut memory = current_fixture();
        let world = 0x90000u32;
        let tr = 0x62000;
        let p_tr = 0x72000u32;
        let layout = crate::read_layout::ReadLayout::for_build(memory.build);
        memory
            .inner
            .map(BASE + layout.world, world.to_le_bytes().to_vec());
        memory.inner.map(
            world + 0x38,
            [22i32.to_le_bytes(), 37i32.to_le_bytes()].concat(),
        );
        memory.inner.map(p_tr, vec![0; 0x84]);
        for (object, other, table, transform) in [
            (PORTAL, OTHER, 0xd0000u32, tr),
            (OTHER, PORTAL, 0xd1000, p_tr),
        ] {
            memory
                .write(object, &(BASE + CURRENT_PORTAL_TYPE).to_le_bytes())
                .unwrap();
            memory.write(object + 0x6c, &world.to_le_bytes()).unwrap();
            memory
                .write(object + 0x28, &transform.to_le_bytes())
                .unwrap();
            memory.write(transform + 4, &object.to_le_bytes()).unwrap();
            memory.inner.map(
                object + 0x1d4,
                [
                    table.to_le_bytes(),
                    (table + 4).to_le_bytes(),
                    (table + 4).to_le_bytes(),
                ]
                .concat(),
            );
            memory.inner.map(table, other.to_le_bytes().to_vec());
        }
        memory.write(p_tr + 0x7c, &186122u32.to_le_bytes()).unwrap();
        let mut game = Game::new(&mut memory, BASE);
        let mut row = game.scan_magic_portals().unwrap().remove(0);
        assert!(game.is_return_endpoint(&row));
        row.timer = 3600.;
        assert!(game.is_return_endpoint(&row));
        row.identity.as_mut().unwrap().col = 55;
        assert!(!game.is_return_endpoint(&row));
        row.identity.as_mut().unwrap().col = 21;
        game.mem
            .write(p_tr + 0x7c, &186124u32.to_le_bytes())
            .unwrap();
        assert!(!game.is_return_endpoint(&row));
        game.mem
            .write(p_tr + 0x7c, &186122u32.to_le_bytes())
            .unwrap();
        game.mem.write(0xd1000, &0u32.to_le_bytes()).unwrap();
        assert!(!game.is_return_endpoint(&row));
    }

    #[test]
    fn current_steam_rejects_wrong_manager_type_and_retired_portals() {
        let mut memory = current_fixture();
        memory.write(MANAGER, &0u32.to_le_bytes()).unwrap();
        assert!(Game::new(&mut memory, BASE).scan_magic_portals().is_err());
        for (offset, value) in [
            (0, BASE + STEAM_275_PORTAL_VTABLE_RVA),
            (REMOVED as u32, 1),
            (DESTROYED as u32, 1),
            (NEED_CLOSE, 1),
            (SIGNATURE_X, f32::NAN.to_bits()),
        ] {
            let mut memory = current_fixture();
            memory.write(PORTAL + offset, &value.to_le_bytes()).unwrap();
            let mut game = Game::new(&mut memory, BASE);
            assert!(game.scan_magic_portals().unwrap().is_empty());
            assert!(game.close_magic_portal_at(ENTRIES, PORTAL).is_err());
        }
    }

    #[test]
    fn empty_manager_array_is_a_verified_empty_read() {
        let mut memory = fixture();
        memory
            .write(
                MANAGER + GAME_OBJECTS,
                &[
                    ENTRIES.to_le_bytes(),
                    ENTRIES.to_le_bytes(),
                    ENTRIES.to_le_bytes(),
                ]
                .concat(),
            )
            .unwrap();
        let game = Game::new(&mut memory, BASE);

        assert_eq!(game.scan_magic_portals().unwrap(), Vec::new());
    }

    #[test]
    fn populated_manager_array_without_portals_is_still_a_verified_empty_read() {
        let mut memory = fixture();
        memory
            .write(
                MANAGER + GAME_OBJECTS,
                &[
                    ENTRIES.to_le_bytes(),
                    (ENTRIES + 8).to_le_bytes(),
                    (ENTRIES + 8).to_le_bytes(),
                ]
                .concat(),
            )
            .unwrap();
        memory.write(ENTRIES, &OTHER.to_le_bytes()).unwrap();
        memory.write(ENTRIES + 4, &OTHER.to_le_bytes()).unwrap();
        let game = Game::new(&mut memory, BASE);

        assert_eq!(game.scan_magic_portals().unwrap(), Vec::new());
    }

    #[test]
    fn unknown_steam_build_cannot_fall_back_to_an_older_portal_layout() {
        let mut memory = BuildMemory {
            inner: fixture(),
            build: Some(ctw_memory::STEAM_27501645 + 1),
        };
        let game = Game::new(&mut memory, BASE);

        let error = game.scan_magic_portals().unwrap_err();
        assert!(error.contains("拒绝使用其他版本地址"));
    }

    #[test]
    fn skips_closed_or_invalid_signature_portals() {
        let mut memory = fixture();
        memory.write(PORTAL + NEED_CLOSE, &[1]).unwrap();
        let game = Game::new(&mut memory, BASE);
        let portals = game.scan_magic_portals().unwrap();
        assert_eq!(portals.len(), 1);
        assert_eq!(portals[0].need_close, 1);
    }

    #[test]
    fn active_portal_ignores_adjacent_bytes_after_the_close_flag() {
        let mut memory = fixture();
        memory
            .write(PORTAL + NEED_CLOSE, &[0, 0, 0x80, 0x3F])
            .unwrap();
        let mut game = Game::new(&mut memory, BASE);
        let portals = game.scan_magic_portals().unwrap();
        assert_eq!(portals.len(), 1);
        assert_eq!(portals[0].need_close, 0);
        assert_eq!(
            game.write_magic_portal_timer_at(ENTRIES, PORTAL, 300.0)
                .unwrap(),
            (123.5, 300.0)
        );
        assert_eq!(game.close_magic_portal_at(ENTRIES, PORTAL).unwrap(), 300.0);
    }

    #[test]
    fn skips_destroyed_portal_objects_before_timer_filtering() {
        let mut memory = fixture();
        memory.write(PORTAL + DESTROYED as u32, &[1]).unwrap();
        let game = Game::new(&mut memory, BASE);

        assert!(game.scan_magic_portals().unwrap().is_empty());
    }

    #[test]
    fn rejects_malformed_manager_array_before_scanning() {
        let mut memory = fixture();
        memory
            .write(MANAGER + GAME_OBJECTS + 4, &(ENTRIES - 4).to_le_bytes())
            .unwrap();
        let game = Game::new(&mut memory, BASE);
        assert!(game.scan_magic_portals().is_err());
    }

    #[test]
    fn writes_only_a_scanned_active_portal_and_reads_back_the_timer() {
        let mut memory = fixture();
        let game = Game::new(&mut memory, BASE);
        let mut game = game;

        assert_eq!(
            game.write_magic_portal_timer(PORTAL, 300.0).unwrap(),
            (123.5, 300.0)
        );
        assert_eq!(game.peek_f32(PORTAL + TIMER), Some(300.0));
        assert!(game.write_magic_portal_timer(OTHER, 400.0).is_err());
        assert_eq!(game.peek_f32(PORTAL + TIMER), Some(300.0));
    }

    #[test]
    fn object_slot_change_is_rejected_even_when_the_object_address_is_reused() {
        let mut memory = fixture();
        memory.write(ENTRIES, &OTHER.to_le_bytes()).unwrap();
        memory.write(ENTRIES + 4, &PORTAL.to_le_bytes()).unwrap();
        let mut game = Game::new(&mut memory, BASE);
        assert!(game
            .write_magic_portal_timer_at(ENTRIES, PORTAL, 300.0)
            .is_err());
        assert_eq!(game.peek_f32(PORTAL + TIMER), Some(123.5));
        assert_eq!(
            game.write_magic_portal_timer_at(ENTRIES + 4, PORTAL, 300.0)
                .unwrap(),
            (123.5, 300.0)
        );
    }

    #[test]
    fn rejects_invalid_timer_without_mutating_the_portal() {
        let mut memory = fixture();
        let mut game = Game::new(&mut memory, BASE);

        assert!(game
            .write_magic_portal_timer(PORTAL, f32::INFINITY)
            .is_err());
        assert!(game.write_magic_portal_timer(PORTAL, 0.0).is_err());
        assert_eq!(game.peek_f32(PORTAL + TIMER), Some(123.5));
    }

    #[test]
    fn zero_or_non_finite_post_write_timer_is_not_an_active_portal() {
        assert!(valid_active_timer(1.0));
        assert!(!valid_active_timer(0.01));
        assert!(!valid_active_timer(0.0));
        assert!(!valid_active_timer(f32::NAN));
        assert!(!valid_active_timer(f32::INFINITY));
        assert!(!valid_active_timer(MAX_ACTIVE_TIMER + 1.0));
    }

    #[test]
    fn close_requests_game_cleanup_by_zeroing_only_the_active_portal_timer() {
        let mut memory = fixture();
        let mut game = Game::new(&mut memory, BASE);

        assert_eq!(game.close_magic_portal(PORTAL).unwrap(), 123.5);
        assert_eq!(game.peek_f32(PORTAL + TIMER), Some(0.0));
        assert!(game.scan_magic_portals().unwrap().is_empty());
    }
}
