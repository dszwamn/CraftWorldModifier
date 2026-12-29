//! 游戏语义层：偏移表 + 读取逻辑。
//!
//! 这一层只依赖 `MemorySource`，不关心内存从哪来 —— 真进程、录制镜像、Mock 都能跑。
//! 所以同一个 `read_gold` 既能连游戏用，也能在离线差分里对着 Python 实现比。
//!
//! 移植原则：**照抄 Python 的控制流，包括它的失败路径**。原实现里每一次
//! `pm.read_int` 抛异常都会让整个方法返回 `None`；这里每个读取都返回 `Option`，
//! 任意一步失败就短路成 `None`，而不是拿 0 当默认值 —— 0 是合法的金币数。

use ctw_memory::MemorySource;

#[cfg(test)]
mod gold_tests;
#[cfg(test)]
mod vital_tests;

pub mod names;
pub mod hero;
pub mod read_layout;

pub mod cave;
/// 32 位进程里的模块基址偏移。全部来自 `craft_web_v1.0.py`，改动前请对照源码行号。
pub mod creatures;
pub mod magic;
pub mod portals;
pub mod recipes;
pub mod skill_slots;
pub mod rooms;
pub mod write_policy;
pub use creatures::{creature_by_vtable, creature_health_layout, CreatureRow, CREATURE_VTABLES};
#[cfg(windows)]
pub use magic::scan_magic_items_parallel;
pub use magic::{MagicDef, MagicField, MagicItem, MAGIC_DEFS};
pub use rooms::RoomRow;

pub mod offsets {
    /// v1：金币管理器指针（`gp()`，源码 10049 行）
    pub const V1_GOLD_MGR: u32 = 0xDE3BB0;
    /// v1：管理器到金币对象的偏移
    pub const V1_GOLD_MGR_OBJ: u32 = 0x1C;
    /// v1：金币对象里的加密值与密钥
    pub const V1_GOLD_ENC: u32 = 0x4C34;
    pub const V1_GOLD_KEY: u32 = 0x4ADC;
    /// 第二份副本与它自己的密钥（write_gold 两份都要写）
    pub const V1_GOLD_ENC2: u32 = 0x4C38;
    pub const V1_GOLD_KEY2: u32 = 0x4C3C;

    /// v2：资源管理器（源码 771 行）
    pub const V2_RESOURCE_MGR: u32 = 0xCA065C;
    pub const V2_RES_ARR_BASE: u32 = 0x1C;
    pub const V2_RES_ARR_END: u32 = 0x20;
    pub const V2_RES_ELEM_SIZE: u32 = 0x2D0;
    /// 金币在资源数组里的下标（源码 783 行）
    pub const V2_GOLD_INDEX: u32 = 188;
    pub const V2_GOLD_KEY: u32 = 0x94;
    pub const V2_GOLD_ENC: u32 = 0x204;

    /// 法力对象（源码 983-996 行）。v2 是 `V2_MANAGER_ARRAY + V2_MANA_OBJ_INDEX`，
    /// 注意这里加的是字节偏移，不是下标 —— 原代码就是直接相加。
    pub const V2_MANA_OBJ: u32 = 0xC919A0 + 0x20;
    pub const V2_MANA_CUR_OFF: u32 = 0x7C;
    pub const V2_MANA_MAX_OFF: u32 = 0x68;
    pub const V1_MANA_OBJ: u32 = 0xDC3628;
    pub const V1_MANA_CUR_OFF: u32 = 0x64;
    pub const V1_MANA_MAX_OFF: u32 = 0x50;
    /// 加密值在 +0，密钥在 +8
    pub const MANA_KEY_DELTA: u32 = 0x8;
    /// v2 的显示缓存地址（原实现写完对象后顺手同步，best-effort）
    pub const V2_MANA_DISPLAY: u32 = 0xC96560;

    /// 经验对象
    pub const V2_XP_OFFSET: u32 = 0xC919B0;
    pub const V1_XP_OFFSET: u32 = 0xDC3618;
    pub const XP_VALUE: u32 = 0x10;
    pub const XP_LEVEL: u32 = 0x0C;
    pub const XP_TABLE: u32 = 0x14;
    pub const XP_TABLE_MIN_PTR: i32 = 0x10_0000;
    pub const XP_ENTRY_SIZE: i32 = 12;

    /// 怪物波次倒计时
    pub const V2_TIMER_OFFSET: u32 = 0xC950B8;
    pub const V1_TIMER_OFFSET: u32 = 0xDC8858;
    pub const V2_TIMER_PTR: u32 = 0x24;
    pub const V1_TIMER_PTR: u32 = 0x24;
    pub const MIN_PLAUSIBLE_POINTER: i32 = 0x1_0000;
}

/// 一次会话内的布局判定缓存，对应 Python 的 `_v2_cache`。
#[derive(Debug, Default)]
pub struct Layout {
    pub v2: Option<bool>,
}

pub struct Game<'a, M: MemorySource> {
    pub mem: &'a mut M,
    pub base: u32,
    pub layout: Layout,
    pub reads: read_layout::ReadLayout,
}

impl<'a, M: MemorySource> Game<'a, M> {
    pub fn new(mem: &'a mut M, base: u32) -> Self {
        Self {
            reads: read_layout::ReadLayout::for_build(mem.read_build()),
            mem,
            base,
            layout: Layout::default(),
        }
    }

    /// `pm.read_int` —— **有符号** 32 位。原实现用的就是 `ctypes.c_int`。
    fn read_i32(&self, addr: u32) -> Option<i32> {
        let raw = self.mem.read(addr, 4).ok()?;
        Some(i32::from_le_bytes(raw.try_into().ok()?))
    }

    /// `gp()`：v1 的金币管理器。
    pub fn gp(&self) -> Option<u32> {
        let mgr = self.read_i32(self.base.wrapping_add(offsets::V1_GOLD_MGR))?;
        if mgr == 0 {
            return None;
        }
        let object = self.read_i32((mgr as u32).wrapping_add(offsets::V1_GOLD_MGR_OBJ))?;
        if object == 0 {
            None
        } else {
            Some(object as u32)
        }
    }

    /// `_detect_v2()`。
    ///
    /// 先看 exe 路径（原实现用 psutil，这里由调用方传入），再回落到结构探测：
    /// 资源管理器的数组首尾指针都存在且 `start < end` 才算 v2。
    pub fn detect_v2(&mut self, exe_path: Option<&str>) -> bool {
        if self.reads.steam.is_some() {
            self.layout.v2 = Some(false);
            return false;
        }
        if let Some(cached) = self.layout.v2 {
            return cached;
        }
        if let Some(path) = exe_path {
            let lower = path.to_lowercase();
            if lower.contains("dragon") || lower.contains("巨龙") {
                self.layout.v2 = Some(true);
                return true;
            }
            if lower.contains("crafttheworld") || lower.contains("steam") {
                self.layout.v2 = Some(false);
                return false;
            }
        }
        if let Some(mgr) = self.read_i32(self.base.wrapping_add(offsets::V2_RESOURCE_MGR)) {
            if mgr != 0 {
                let base = mgr as u32;
                let start = self.read_i32(base.wrapping_add(offsets::V2_RES_ARR_BASE));
                let end = self.read_i32(base.wrapping_add(offsets::V2_RES_ARR_END));
                if let (Some(start), Some(end)) = (start, end) {
                    if start != 0 && end != 0 && start < end {
                        self.layout.v2 = Some(true);
                        return true;
                    }
                }
            }
        }
        self.layout.v2 = Some(false);
        false
    }

    /// `_v2_gold_ptr()`。
    pub fn v2_gold_ptr(&self) -> Option<u32> {
        let mgr = self.read_i32(self.base.wrapping_add(offsets::V2_RESOURCE_MGR))?;
        if mgr == 0 {
            return None;
        }
        let start = self.read_i32((mgr as u32).wrapping_add(offsets::V2_RES_ARR_BASE))?;
        if start == 0 {
            return None;
        }
        Some(
            (start as u32)
                .wrapping_add(offsets::V2_GOLD_INDEX.wrapping_mul(offsets::V2_RES_ELEM_SIZE)),
        )
    }

    fn read_f32(&self, addr: u32) -> Option<f32> {
        let raw = self.mem.read(addr, 4).ok()?;
        Some(f32::from_le_bytes(raw.try_into().ok()?))
    }

    /// 加密浮点：`f32(enc ^ key)`。原实现用 `struct.pack("I", ...)` 再解成 float。
    fn decode_float(&self, enc_addr: u32) -> Option<f32> {
        let enc = self.read_i32(enc_addr)?;
        let key = self.read_i32(enc_addr.wrapping_add(offsets::MANA_KEY_DELTA))?;
        Some(f32::from_bits((enc as u32) ^ (key as u32)))
    }

    /// `read_mana()` —— 返回（当前, 上限）。
    ///
    /// 失败返回 `None` 而不是 0：0 是合法法力。
    pub fn read_mana(&mut self, exe_path: Option<&str>) -> Option<(f32, f32)> {
        if self.detect_v2(exe_path) {
            if let Some(obj) = self.read_i32(self.base.wrapping_add(offsets::V2_MANA_OBJ)) {
                if obj != 0 && obj > 0x10000 {
                    let object = obj as u32;
                    let current = self.decode_float(object.wrapping_add(offsets::V2_MANA_CUR_OFF));
                    let maximum = self.decode_float(object.wrapping_add(offsets::V2_MANA_MAX_OFF));
                    if let (Some(current), Some(maximum)) = (current, maximum) {
                        if current.is_finite() && maximum.is_finite() {
                            return Some((current, maximum));
                        }
                    }
                }
            }
        }
        let object = self.read_i32(self.base.wrapping_add(self.reads.game))?;
        if !valid_runtime_pointer(object) {
            return None;
        }
        let object = object as u32;
        let current = self.decode_float(object.wrapping_add(offsets::V1_MANA_CUR_OFF))?;
        let maximum = self.decode_float(object.wrapping_add(offsets::V1_MANA_MAX_OFF))?;
        if !current.is_finite() || !maximum.is_finite() {
            return None;
        }
        Some((current, maximum))
    }

    /// `_read_mana_pair()` —— 在 `read_mana` 之上加范围校验。
    ///
    /// 原实现拒绝：非有限值、当前值 < 0、上限 <= 0、任一项超过 1e8。
    /// 不通过就返回 `None`，让调用方报「读取失败」，而不是把 0 当成真实法力。
    pub fn read_mana_pair(&mut self, exe_path: Option<&str>) -> Option<(f32, f32)> {
        let (current, maximum) = self.read_mana(exe_path)?;
        if !current.is_finite() || !maximum.is_finite() {
            return None;
        }
        if current < 0.0 || maximum <= 0.0 {
            return None;
        }
        const CONTROL_MAX: f32 = 100_000_000.0;
        if current > CONTROL_MAX || maximum > CONTROL_MAX {
            return None;
        }
        Some((current, maximum))
    }

    /// 定位法力对象，返回 (对象地址, 当前值偏移, 上限值偏移)。
    fn mana_object(&mut self, exe_path: Option<&str>) -> Option<(u32, u32, u32)> {
        if self.detect_v2(exe_path) {
            if let Some(obj) = self.read_i32(self.base.wrapping_add(offsets::V2_MANA_OBJ)) {
                if obj != 0 && obj > 0x10000 {
                    return Some((
                        obj as u32,
                        offsets::V2_MANA_CUR_OFF,
                        offsets::V2_MANA_MAX_OFF,
                    ));
                }
            }
        }
        let object = self
            .read_i32(self.base.wrapping_add(self.reads.game))
            .or_else(|| self.read_i32(self.base.wrapping_add(offsets::V1_MANA_OBJ)))?;
        if object == 0 {
            return None;
        }
        Some((
            object as u32,
            offsets::V1_MANA_CUR_OFF,
            offsets::V1_MANA_MAX_OFF,
        ))
    }

    /// `write_mana(val)` —— 写当前法力（双副本加密浮点，写后读回，不一致回滚）。
    ///
    /// 原实现在 v2 下还会顺手写一个显示缓存；这里一并同步，失败不影响结果。
    pub fn write_mana(&mut self, value: f32, exe_path: Option<&str>) -> Result<(), String> {
        if !value.is_finite() || value < 0.0 || value > 100_000_000.0 {
            return Err("法力数值超出允许范围".to_string());
        }
        let (object, cur_off, _) = self
            .mana_object(exe_path)
            .ok_or_else(|| "法力对象未定位到".to_string())?;
        let address = object.wrapping_add(cur_off);
        let before = self
            .decode_float(address)
            .ok_or_else(|| "读不到当前法力".to_string())?;
        self.write_secure_float(address, value)
            .ok_or_else(|| "当前法力写入失败".to_string())?;
        match self.decode_float(address) {
            Some(actual) if (actual - value).abs() <= 0.11 => {
                if self.detect_v2(exe_path) {
                    let _ = self.mem.write(
                        self.base.wrapping_add(offsets::V2_MANA_DISPLAY),
                        &value.to_le_bytes(),
                    );
                }
                Ok(())
            }
            _ => {
                let _ = self.write_secure_float(address, before);
                Err("当前法力写后读回不一致，已恢复写前数值".to_string())
            }
        }
    }

    /// `write_mana_max(val)` —— 写法力上限，规则同上。
    pub fn write_mana_max(&mut self, value: f32, exe_path: Option<&str>) -> Result<(), String> {
        if !value.is_finite() || value <= 0.0 || value > 100_000_000.0 {
            return Err("法力上限必须是大于 0 的有效数值".to_string());
        }
        let (object, _, max_off) = self
            .mana_object(exe_path)
            .ok_or_else(|| "法力对象未定位到".to_string())?;
        let address = object.wrapping_add(max_off);
        let before = self
            .decode_float(address)
            .ok_or_else(|| "读不到法力上限".to_string())?;
        self.write_secure_float(address, value)
            .ok_or_else(|| "法力上限写入失败".to_string())?;
        match self.decode_float(address) {
            Some(actual) if (actual - value).abs() <= 0.11 => {
                if self.detect_v2(exe_path) {
                    let _ = self.mem.write(
                        self.base.wrapping_add(offsets::V2_MANA_DISPLAY),
                        &value.to_le_bytes(),
                    );
                }
                Ok(())
            }
            _ => {
                let _ = self.write_secure_float(address, before);
                Err("法力上限写后读回不一致，已恢复写前数值".to_string())
            }
        }
    }

    /// 定位经验对象，返回 (对象地址, 经验字段地址)。
    fn xp_object(&mut self, exe_path: Option<&str>) -> Option<u32> {
        let source = if self.detect_v2(exe_path) {
            self.base.checked_add(offsets::V2_XP_OFFSET)?
        } else {
            // Recognized Steam builds use the build-specific read layout. The
            // legacy V1 constant is only equivalent for an unknown image.
            self.base.checked_add(self.reads.levels)?
        };
        let object = self.read_i32(source)?;
        if object == 0 || !valid_runtime_pointer(object) {
            return None;
        }
        Some(object as u32)
    }

    /// `write_xp(val)` —— 写经验值（int32，写后读回，不一致回滚）。
    ///
    /// 原实现直接写 `object + 0x10`；等级表没有完整定位，所以这里只改经验存储值，
    /// 不假装触发原生升级结算。
    pub fn write_xp(&mut self, value: i32, exe_path: Option<&str>) -> Result<(), String> {
        if value < 0 {
            return Err("目标经验不能为负".to_string());
        }
        let object = self
            .xp_object(exe_path)
            .ok_or_else(|| "经验对象未读取到".to_string())?;
        let address = object.wrapping_add(offsets::XP_VALUE);
        let before = self
            .read_i32(address)
            .ok_or_else(|| "读不到当前经验".to_string())?;
        self.write_i32(address, value)
            .map_err(|_| "经验写入失败".to_string())?;
        match self.read_i32(address) {
            Some(now) if now == value => Ok(()),
            _ => {
                let _ = self.write_i32(address, before);
                Err("经验写后读回不一致，已恢复写前数值".to_string())
            }
        }
    }

    /// `read_xp()` —— 返回（经验, 等级, 下一级所需）。
    pub fn read_xp(&mut self, exe_path: Option<&str>) -> Option<(i32, i32, i32)> {
        self.read_xp_window(exe_path)
            .map(|(xp, level, _, next)| (xp, level, next))
    }

    /// Read the two cumulative thresholds from the same table as the level.
    pub fn read_xp_window(
        &mut self,
        exe_path: Option<&str>,
    ) -> Option<(i32, i32, Option<i32>, i32)> {
        if self.detect_v2(exe_path) {
            if let Some(pointer) = self.read_i32(self.base.wrapping_add(offsets::V2_XP_OFFSET)) {
                if pointer != 0 {
                    let pointer = pointer as u32;
                    let xp = self.read_i32(pointer.wrapping_add(offsets::XP_VALUE))?;
                    let level = self.read_i32(pointer.wrapping_add(offsets::XP_LEVEL))?;
                    if !(0 < level && level <= 9999) {
                        return None;
                    }
                    let table = self.read_i32(pointer.wrapping_add(offsets::XP_TABLE))?;
                    let next = if table != 0 {
                        self.read_i32((table as u32).wrapping_add(0x1C))?
                    } else {
                        0
                    };
                    if xp < 0 || next < 0 {
                        return None;
                    }
                    return Some((xp, level, None, next));
                }
            }
        }
        let source = self.base.checked_add(self.reads.levels)?;
        let pointer = self.read_i32(source)?;
        if !valid_runtime_pointer(pointer) {
            return None;
        }
        let pointer = pointer as u32;
        let xp = self.read_i32(pointer.wrapping_add(offsets::XP_VALUE))?;
        let level = self.read_i32(pointer.wrapping_add(offsets::XP_LEVEL))?;
        if !(0 < level && level <= 9999) {
            return None;
        }
        let table = self.read_i32(pointer.wrapping_add(offsets::XP_TABLE))?;
        let (start, next) = if valid_runtime_pointer(table) {
            let stride = offsets::XP_ENTRY_SIZE as u32;
            let current = (table as u32).checked_add(level as u32 * stride + 4)?;
            let next = self.read_i32(current)?;
            let start = if level == 1 {
                Some(0)
            } else {
                self.read_i32(current - stride)
            };
            (start.filter(|v| *v >= 0 && *v < next), next)
        } else {
            (None, 0)
        };
        if xp < 0
            || next < 0
            || self.read_i32(source)? != pointer as i32
            || self.read_i32(pointer + offsets::XP_LEVEL)? != level
            || self.read_i32(pointer + offsets::XP_TABLE)? != table
        {
            return None;
        }
        Some((xp, level, start, next))
    }

    /// `_read_wave_countdown_seconds()` —— 怪物波次倒计时（秒）。
    ///
    /// 原实现重试 3 次（每次间隔 30ms）以跨过存档载入时的几帧空窗。
    /// 这里不做重试：调用方可以自己重试，而且阻塞 90ms 会卡住 UI 线程。
    pub fn read_timer_seconds(&mut self, exe_path: Option<&str>) -> Option<f32> {
        let offset = if self.detect_v2(exe_path) {
            offsets::V2_TIMER_OFFSET
        } else {
            self.reads.waves
        };
        let source = self.base.checked_add(offset)?;
        let pointer = self.read_i32(source)?;
        if !valid_runtime_pointer(pointer) {
            return None;
        }
        let field = if self.layout.v2 == Some(true) {
            offsets::V2_TIMER_PTR
        } else {
            offsets::V1_TIMER_PTR
        };
        let seconds = self.read_f32((pointer as u32).checked_add(field)?)?;
        if !seconds.is_finite() || seconds < 0.0 || self.read_i32(source) != Some(pointer) {
            return None;
        }
        Some(seconds)
    }

    /// Only edit the previously supported money slot. Cross-check the slot
    /// name, index and both quantity copies. Steam read profiles stay read-only.
    pub fn write_gold(&mut self, amount: u32) -> Option<u32> {
        let before = self.read_money()?;
        self.write_gold_checked(before, amount).ok()
    }

    pub fn write_gold_checked(&mut self, expected: u32, amount: u32) -> Result<u32, String> {
        if self
            .mem
            .read_build()
            .is_some_and(|build| !ctw_memory::supports_steam_write(Some(build)))
        {
            return Err("当前构建尚未开放金币写入".into());
        }
        if expected > 2_000_000_000 || amount > 2_000_000_000 {
            return Err("金币超出允许范围".into());
        }
        let (slot, before) = self.money_record().ok_or("库存金币记录未确认")?;
        if self.reads.steam.is_some() {
            self.update_quantity(slot, amount as i32, Some(expected as i32))?;
            if self.money_record() != Some((slot, amount)) {
                return Err("金币回读不符，请重新读取余额".into());
            }
            return Ok(amount);
        }
        let root = self.gp().ok_or("金币所属世界未确认")?;
        let field = root
            .checked_add(offsets::V1_GOLD_ENC)
            .ok_or("金币槽位无效")?;
        if before != expected || slot.checked_add(item_qty_offsets::ENC1) != Some(field) {
            return Err("金币来源或当前余额已变化".into());
        }
        self.update_quantity(slot, amount as i32, Some(expected as i32))?;
        if self.money_record() != Some((slot, amount)) {
            return Err("金币回读不符，请重新读取余额".into());
        }
        Ok(amount)
    }

    /// `read_gold()` —— 返回解密后的金币数。
    ///
    /// v2 走资源数组；v1 走 `gp()` 指向的对象，用两个字段异或。
    pub fn read_gold(&mut self, exe_path: Option<&str>) -> Option<u32> {
        if !self.detect_v2(exe_path) && self.reads.steam.is_some() {
            return self.read_money();
        }
        if self.detect_v2(exe_path) {
            if let Some(ptr) = self.v2_gold_ptr() {
                let key = self.read_i32(ptr.wrapping_add(offsets::V2_GOLD_KEY));
                let enc = self.read_i32(ptr.wrapping_add(offsets::V2_GOLD_ENC));
                if let (Some(key), Some(enc)) = (key, enc) {
                    return Some((key as u32) ^ (enc as u32));
                }
            }
        }
        let object = self.gp()?;
        let enc = self.read_i32(object.wrapping_add(offsets::V1_GOLD_ENC))?;
        let key = self.read_i32(object.wrapping_add(offsets::V1_GOLD_KEY))?;
        Some((key as u32) ^ (enc as u32))
    }
}

/// 物品槽（CraftResource）用的偏移。源码 795-801 行。
pub mod item_offsets {
    /// 物品数组：`base + 0xDE3BB0` → 管理器 → +0x1C/+0x20 是 vector 首尾。
    /// 注意这和金币管理器是**同一个**：`gp()` 返回的就是数组首元素。
    pub const V1_WORLD: u32 = 0xDE3BB0;
    pub const ARR_START: u32 = 0x1C;
    pub const ARR_END: u32 = 0x20;
    pub const SLOT_SIZE: u32 = 0x290;
    /// CraftResource::Id，运行时验证过等于 vector 下标
    pub const RESOURCE_ID: u32 = 0x050;
    pub const NAME_EN: u32 = 0x5C;
    pub const NAME_CN: u32 = 0x134;
    /// 数量：加密值 + 密钥，异或后按有符号解释
    pub const COUNT_DEC: u32 = 0x08C;
    pub const COUNT_ENC: u32 = 0x1E4;
    // Match the largest inventory transaction/history supported by the app.
    // Names and rows are still read in bounded chunks.
    pub const MAX_SLOTS: u32 = 10_000;
    pub const MAX_ID_BYTES: usize = 160;
}

/// 个人技能槽用的偏移。源码 816-819 行。
pub mod skill_offsets {
    /// Worker 里的技能 vector：begin / end / cap
    pub const V1_VECTOR: u32 = 0x888;
    pub const RECORD_SIZE: u32 = 0x2C;
    pub const VALUE_OFF: u32 = 0x04;
    /// 技能定义里的 ASCII id
    pub const DEF_ID_OFF: u32 = 0x58;
    pub const MAX_COUNT: u32 = 32;
}

/// 技能 id → 中文名（源码 `V1_PERSONAL_SKILL_TITLES`，14 项）。
pub const PERSONAL_SKILL_TITLES: [(&str, &str); 14] = [
    ("logger", "伐木"),
    ("miner", "采矿"),
    ("fisher", "钓鱼"),
    ("swordsman", "战斗"),
    ("archer", "射击"),
    ("cook", "烹饪"),
    ("smith", "锻造"),
    ("carpenter", "木工"),
    ("mage", "法师"),
    ("miller", "碾磨"),
    ("hunter", "狩猎"),
    ("climber", "攀爬"),
    ("swimmer", "游泳"),
    ("stonecutter", "石匠"),
];

fn skill_title(id: &str) -> Option<&'static str> {
    PERSONAL_SKILL_TITLES
        .iter()
        .find(|(key, _)| *key == id)
        .map(|(_, title)| *title)
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// 公开的只读入口：`MemorySource` 的读方法在 trait 上，外部 crate 调不到，
    /// 所以这里包一层给命令层用。
    pub fn peek_i32(&self, address: u32) -> Option<i32> {
        self.read_i32(address)
    }

    pub fn peek_f32(&self, address: u32) -> Option<f32> {
        self.read_f32(address)
    }

    /// 写一段原始字节（给「补丁开关」这类命令层用）。
    pub fn poke_bytes(&mut self, address: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
        self.mem.write(address, bytes)
    }

    /// 写一个 i32（小端）。给命令层用，带错误返回。
    pub fn write_i32(&mut self, address: u32, value: i32) -> ctw_memory::Result<()> {
        self.mem.write(address, &value.to_le_bytes())
    }

    pub fn peek_bytes(&self, address: u32, length: usize) -> Option<Vec<u8>> {
        self.mem
            .read(address, length)
            .ok()
            .filter(|bytes| bytes.len() == length)
    }
}

/// 物品数量字段的偏移。源码 1933 行附近。
pub mod item_qty_offsets {
    /// CraftResource::Count（加密值）
    pub const DEC1: u32 = 0x08C;
    /// CountCryptKey
    pub const ENC1: u32 = 0x1E4;
    /// CountDuplicate（加密值）
    pub const DEC2: u32 = 0x1E8;
    /// CountDuplicateCryptKey
    pub const ENC2: u32 = 0x1EC;
}

mod quantity;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemQuantityChange {
    pub name_en: String,
    pub before: i32,
    pub after: i32,
}

/// 八个装备槽的固定偏移。源码 841-851 行。
pub const EQUIPMENT_SLOTS: [(&str, &str, u32); 8] = [
    ("item_1", "饰品 1", 0x7BC),
    ("helmet", "头盔", 0x7A4),
    ("pick", "镐", 0x7B0),
    ("armor", "盔甲", 0x7AC),
    ("weapon", "武器", 0x7B8),
    ("boots", "鞋子", 0x7A8),
    ("item_2", "饰品 2", 0x7C0),
    ("axe", "斧", 0x7B4),
];

/// 一个装备槽的当前值；`-1` 表示空。
#[derive(Debug, Clone, PartialEq)]
pub struct EquipmentSlot {
    pub key: &'static str,
    pub title: &'static str,
    pub value: i32,
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// Read every slot without treating an unreadable value as an empty slot.
    pub fn read_equipment_checked(&mut self, worker: u32) -> Result<Vec<EquipmentSlot>, String> {
        EQUIPMENT_SLOTS
            .iter()
            .map(|(key, title, offset)| {
                let value = self
                    .read_i32(worker.wrapping_add(*offset))
                    .ok_or_else(|| format!("{title}装备槽读取失败"))?;
                Ok(EquipmentSlot { key, title, value })
            })
            .collect()
    }

    /// `get_dwarf_equipment` 的槽位部分：读八个槽的原始编号。
    ///
    /// `0xFFFFFFFF` 在游戏里表示「没有装备」，读成 -1 而不是 4294967295。
    /// 编号到装备名的映射要扫描装备目录，那是另一步。
    pub fn read_equipment(&mut self, worker: u32) -> Vec<EquipmentSlot> {
        EQUIPMENT_SLOTS
            .iter()
            .map(|(key, title, offset)| EquipmentSlot {
                key,
                title,
                value: match self.read_i32(worker.wrapping_add(*offset)) {
                    Some(raw) if (raw as u32) == 0xFFFF_FFFF => -1,
                    Some(raw) => raw,
                    None => -1,
                },
            })
            .collect()
    }

    /// `save_dwarf_equipment`：写装备槽，写后回读，对不上就回滚。
    ///
    /// 只改编号本身，不碰游戏的对象引用 —— 和原实现一样，这里只写这八个 int。
    pub fn write_equipment(
        &mut self,
        worker: u32,
        items: &[(&str, i32)],
    ) -> Result<Vec<&'static str>, String> {
        if items.is_empty() {
            return Ok(Vec::new());
        }
        let mut resolved: Vec<(&'static str, u32, i32)> = Vec::new();
        for (key, value) in items {
            let Some((slot_key, _title, offset)) = EQUIPMENT_SLOTS
                .iter()
                .find(|(slot_key, _, _)| slot_key == key)
            else {
                return Err(format!("未知装备槽位：{key}"));
            };
            if *value < -1 {
                return Err("装备编号无效".to_string());
            }
            resolved.push((slot_key, *offset, *value));
        }

        // 写前快照
        let mut before: Vec<(&'static str, u32, i32)> = Vec::new();
        for (key, offset, _value) in &resolved {
            let Some(raw) = self.read_i32(worker.wrapping_add(*offset)) else {
                return Err("写入前读取装备槽失败".to_string());
            };
            before.push((key, *offset, raw));
        }

        let mut changed: Vec<&'static str> = Vec::new();
        for (key, offset, value) in &resolved {
            let raw = if *value < 0 {
                0xFFFF_FFFFu32
            } else {
                *value as u32
            };
            if self
                .mem
                .write(worker.wrapping_add(*offset), &(raw as i32).to_le_bytes())
                .is_err()
            {
                for (rollback_key, rollback_offset, rollback_value) in &before {
                    let _ = rollback_key;
                    let _ = self.mem.write(
                        worker.wrapping_add(*rollback_offset),
                        &rollback_value.to_le_bytes(),
                    );
                }
                return Err(format!("{key} 写入失败"));
            }
            changed.push(key);
        }

        // 回读校验
        for (key, offset, value) in &resolved {
            let expected = if *value < 0 { -1 } else { *value };
            let actual = match self.read_i32(worker.wrapping_add(*offset)) {
                Some(raw) if (raw as u32) == 0xFFFF_FFFF => -1,
                Some(raw) => raw,
                None => {
                    for (_, rollback_offset, rollback_value) in &before {
                        let _ = self.mem.write(
                            worker.wrapping_add(*rollback_offset),
                            &rollback_value.to_le_bytes(),
                        );
                    }
                    return Err(format!("{key} 读回失败"));
                }
            };
            if actual != expected {
                for (_, rollback_offset, rollback_value) in &before {
                    let _ = self.mem.write(
                        worker.wrapping_add(*rollback_offset),
                        &rollback_value.to_le_bytes(),
                    );
                }
                return Err(format!("{key} 读回不一致"));
            }
        }
        Ok(changed)
    }
}

/// 一个个人技能槽。
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalSkill {
    pub id: String,
    pub title: String,
    pub value: f32,
    pub record: u32,
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// `_v1_personal_skill_vector_state`：严格校验过的技能 vector。
    ///
    /// 全零是合法的「没有个人技能」，其它情况必须满足 begin ≤ end ≤ cap、
    /// 跨度是记录大小的整数倍、条数不超过 32。
    fn skill_vector(&self, worker: u32) -> Option<(u32, u32, u32, u32)> {
        let vector = worker.checked_add(skill_offsets::V1_VECTOR)?;
        // An unreadable header must not look like an empty, editable list.
        let raw = self.peek_bytes(vector, 12)?;
        let begin = u32::from_le_bytes(raw.get(..4)?.try_into().ok()?);
        let end = u32::from_le_bytes(raw.get(4..8)?.try_into().ok()?);
        let cap = u32::from_le_bytes(raw.get(8..12)?.try_into().ok()?);
        if begin == 0 && end == 0 && cap == 0 {
            return Some((0, 0, 0, 0));
        }
        if begin == 0 || end == 0 || cap == 0 || begin > end || end > cap {
            return None;
        }
        if begin < 0x10000 || cap >= 0xFFF0_0000 {
            return None;
        }
        let span = end - begin;
        if span % skill_offsets::RECORD_SIZE != 0 {
            return None;
        }
        let count = span / skill_offsets::RECORD_SIZE;
        if count > skill_offsets::MAX_COUNT {
            return None;
        }
        Some((begin, end, cap, count))
    }

    /// `_read_v1_personal_skill_node_id`：record → node → definition → ASCII id。
    fn skill_id(&self, record: u32) -> String {
        let Some(node) = self.read_i32(record) else {
            return String::new();
        };
        self.personal_node_id(node as u32)
    }

    fn personal_node_id(&self, node: u32) -> String {
        if !valid_runtime_pointer(node as i32) {
            return String::new();
        }
        let Some(definition) = self.read_i32(node) else {
            return String::new();
        };
        if !valid_runtime_pointer(definition) {
            return String::new();
        }
        let Some(address) = (definition as u32).checked_add(skill_offsets::DEF_ID_OFF) else {
            return String::new();
        };
        let Ok(raw) = self.mem.read(address, 32) else {
            return String::new();
        };
        let end = raw.iter().position(|byte| *byte == 0).unwrap_or(raw.len());
        let text: String = raw[..end]
            .iter()
            .filter(|byte| byte.is_ascii())
            .map(|byte| *byte as char)
            .collect();
        let id = text.trim().to_lowercase();
        if skill_title(&id).is_some() {
            id
        } else {
            String::new()
        }
    }

    /// `_read_v1_personal_skills_snapshot`：一次连贯的技能快照。
    ///
    /// 游戏可能在读的过程中替换 vector。原实现要求每条记录都校验通过、
    /// id 不重复，并且**读完再验一次 vector 没变**；最多重试 3 次。
    /// 不满足就报错，绝不把「读到一半」的列表当成完整结果。
    pub fn read_personal_skills(&mut self, worker: u32) -> Result<Vec<PersonalSkill>, String> {
        let mut last_error = "技能列表读取不稳定".to_string();
        for _ in 0..3 {
            let Some(header @ (begin, _, _, count)) = self.skill_vector(worker) else {
                last_error = "技能 vector 结构无效".to_string();
                std::thread::sleep(std::time::Duration::from_millis(8));
                continue;
            };
            let mut skills: Vec<PersonalSkill> = Vec::new();
            let mut complete = true;
            for index in 0..count {
                let record = begin.wrapping_add(index.wrapping_mul(skill_offsets::RECORD_SIZE));
                let id = self.skill_id(record);
                if id.is_empty() || skills.iter().any(|skill| skill.id == id) {
                    complete = false;
                    break;
                }
                let Some(value) = self.read_secure_float(
                    record.wrapping_add(skill_offsets::VALUE_OFF),
                    0.0,
                    1_000_000.0,
                    0.10,
                ) else {
                    complete = false;
                    break;
                };
                skills.push(PersonalSkill {
                    title: skill_title(&id).unwrap_or("").to_string(),
                    id,
                    value,
                    record,
                });
            }
            let unchanged = self.skill_vector(worker) == Some(header);
            if complete && unchanged && skills.len() == count as usize {
                return Ok(skills);
            }
            last_error = "技能列表在读取过程中发生变化".to_string();
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        Err(last_error)
    }

    /// `_save_dwarf_personal_skills_write`：改一个已有技能槽的数值。
    ///
    /// 源码这条路是纯内存 —— 校验矮人、复核技能定义、快照 16 字节、
    /// 写 SecureFloat、读回比对，任何一步不符就回滚。
    ///
    /// 增删或替换整组技能由 skill_slots 统一校验。
    pub fn write_personal_skill(
        &mut self,
        worker: u32,
        skill_id: &str,
        value: f64,
        expected: Option<f64>,
    ) -> Result<f64, String> {
        let wanted = skill_id.trim().to_lowercase();
        if wanted.is_empty() {
            return Err("技能 id 不能为空".to_string());
        }
        if !value.is_finite() || value < 0.0 || value > 100_000.0 {
            return Err("技能数值超出 0 ~ 100000".to_string());
        }
        let skills = self.read_personal_skills(worker)?;
        let Some(skill) = skills.iter().find(|item| item.id == wanted) else {
            return Err(format!("这个矮人没有「{wanted}」技能槽"));
        };
        // 源码的乐观并发：调用方给期望值时，实际值必须先对上。
        if let Some(expect) = expected {
            if (skill.value as f64 - expect).abs() > 0.05 {
                return Err(format!(
                    "技能已被游戏或其他操作修改（现在 {:.2}，期望 {:.2}），拒绝覆盖",
                    skill.value, expect
                ));
            }
        }
        let record = skill.record;
        // 写之前再确认一次定义 id，防止 vector 在读取和写入之间被重排。
        if self.skill_id(record) != wanted {
            return Err("技能定义校验失败".to_string());
        }
        let addr = record.wrapping_add(skill_offsets::VALUE_OFF);
        let snapshot = self
            .peek_bytes(addr, 16)
            .ok_or_else(|| "读不到技能原始字节".to_string())?;
        if self.write_secure_float(addr, value as f32).is_none() {
            return Err("写入技能数值失败".to_string());
        }
        let Some(actual) = self.read_secure_float(addr, 0.0, 1_000_000.0, 0.10) else {
            // 读不回来就按源码的做法回滚，别把半写的状态留在游戏里。
            let _ = self.poke_bytes(addr, &snapshot);
            return Err("技能数值读回失败，已回滚".to_string());
        };
        if (actual as f64 - value).abs() > 0.05 {
            let _ = self.poke_bytes(addr, &snapshot);
            return Err(format!("技能数值读回不一致（{actual:.2}），已回滚"));
        }
        Ok(actual as f64)
    }
}

/// Game 对象（全局速度）用的偏移。源码 1003-1008 行。
pub mod game_offsets {
    pub const V1_GAME_VTABLE_RVA: u32 = 0xBAF12C;
    /// +0x148 起 5 个 f32：active_speed, _, _, _, source_speed
    pub const SPEED_ACTIVE: u32 = 0x148;
    /// 只有这个才是玩家可改的源值；+0x148 是帧缓存，游戏自己会刷新
    pub const SPEED_SOURCE: u32 = 0x158;
    pub const MIN_SPEED: f32 = 0.25;
    pub const MAX_SPEED: f32 = 20.0;
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// `_is_time_game_candidate`：确认一个地址真的是 Game 对象。
    pub fn is_game_candidate(&self, address: u32, vtable: u32) -> bool {
        if self.read_i32(address) != Some(vtable as i32) {
            return false;
        }
        let Some((active, source)) = self.read_game_speed(address) else {
            return false;
        };
        active >= 0.0
            && active <= game_offsets::MAX_SPEED
            && source >= 0.01
            && source <= game_offsets::MAX_SPEED
    }

    /// 读（当前生效速度, 玩家设定速度）。
    pub fn read_game_speed(&self, address: u32) -> Option<(f32, f32)> {
        let raw = self
            .mem
            .read(address.wrapping_add(game_offsets::SPEED_ACTIVE), 0x14)
            .ok()?;
        let mut values = [0f32; 5];
        for (index, slot) in values.iter_mut().enumerate() {
            let start = index * 4;
            *slot =
                f32::from_le_bytes([raw[start], raw[start + 1], raw[start + 2], raw[start + 3]]);
        }
        if values.iter().any(|value| !value.is_finite()) {
            return None;
        }
        Some((values[0], values[4]))
    }

    /// 写一份双副本加密浮点（生命/饱食/上限都是这个结构）。
    ///
    /// 只写这两个密文词，不碰旁边的显示缓存 —— 原实现的注释明确记录过：
    /// 老版本顺手写了 `+0x180/+0x188`，结果当场把矮人对象写坏。
    pub fn write_secure_float(&mut self, addr: u32, value: f32) -> Option<()> {
        let key1 = self.read_i32(addr.wrapping_add(8))?;
        let key2 = self.read_i32(addr.wrapping_add(12))?;
        let bits = value.to_bits() as i32;
        self.mem.write(addr, &(bits ^ key1).to_le_bytes()).ok()?;
        self.mem
            .write(addr.wrapping_add(4), &(bits ^ key2).to_le_bytes())
            .ok()?;
        Some(())
    }

    /// `save_dwarf_fields` —— 改一个矮人的坐标/生命/饱食。
    ///
    /// 流程照抄原实现：写前读一遍原值（读不到就拒绝）→ 快照 → 写 →
    /// 回读比对 → 任何一项对不上就回滚到快照。返回改了哪些字段。
    pub fn write_dwarf_fields(
        &mut self,
        worker: u32,
        x: Option<f32>,
        y: Option<f32>,
        hp: Option<f32>,
        sat: Option<f32>,
    ) -> Result<Vec<&'static str>, String> {
        let mut result = self.write_dwarf_fields_batch(&[(worker, x, y, hp, sat)])?;
        Ok(result.pop().unwrap_or_default())
    }

    /// 批量写入多名矮人的坐标、生命和饱食度。
    ///
    /// 全部对象先完成读数和快照，然后一次性提交并统一回读。这样全体恢复
    /// 不需要对每名矮人重复建立一套事务，仍保留逐字段校验和失败回滚。
    pub fn write_dwarf_fields_batch(
        &mut self,
        rows: &[(u32, Option<f32>, Option<f32>, Option<f32>, Option<f32>)],
    ) -> Result<Vec<Vec<&'static str>>, String> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        if self
            .mem
            .read_build()
            .is_some_and(|build| {
                !ctw_memory::supports_steam_write(Some(build))
                    && !self.mem.write_override_enabled()
            })
        {
            return Err("当前构建尚未开放人物属性写入".into());
        }

        struct Snapshot {
            row: usize,
            key: &'static str,
            label: &'static str,
            addr: u32,
            before: Vec<u8>,
            after: Vec<u8>,
            size: usize,
        }

        let mut snapshots = Vec::new();
        let mut changed = vec![Vec::new(); rows.len()];
        for (row, &(worker, x, y, hp, sat)) in rows.iter().enumerate() {
            let sat_limit = self.satiety_limit(worker);
            for (value, label, limit, message) in [
                (x, "X", 20000.0, "X 坐标必须在 0 ～ 20000 范围内"),
                (y, "Y", 20000.0, "Y 坐标必须在 0 ～ 20000 范围内"),
                (hp, "HP", 100000.0, "血量必须在 0 ～ 100000 范围内"),
                (sat, "SAT", sat_limit, "饱食度须在当前居民的上限内"),
            ] {
                if value.is_some_and(|value| !value.is_finite() || !(0.0..=limit).contains(&value))
                {
                    let _ = label;
                    return Err(message.to_string());
                }
            }
            if x.is_none() && y.is_none() && hp.is_none() && sat.is_none() {
                continue;
            }
            let address = |off| worker.checked_add(off).ok_or("人物地址无效");
            let x_addr = address(dwarf_offsets::DWARF_X)?;
            let y_addr = address(dwarf_offsets::DWARF_Y)?;
            let hp_addr = address(dwarf_offsets::DWARF_HP_SECURE)?;
            let sat_addr = address(dwarf_offsets::DWARF_SAT_SECURE)?;
            if x.is_some() && self.read_f32(x_addr).is_none() {
                return Err("写入前读取矮人属性失败".to_string());
            }
            if y.is_some() && self.read_f32(y_addr).is_none() {
                return Err("写入前读取矮人属性失败".to_string());
            }
            if hp.is_some()
                && self
                    .read_secure_float(hp_addr, 0.0, 100000.0, 0.05)
                    .is_none()
            {
                return Err("写入前读取矮人生命值失败".to_string());
            }
            if sat.is_some() && self.read_secure_float(sat_addr, 0.0, sat_limit+0.01, 0.05).is_none() {
                return Err("写入前读取矮人饱食度失败".to_string());
            }
            for (key, label, addr, target, len) in [
                ("x", "X 坐标", x_addr, x, 4),
                ("y", "Y 坐标", y_addr, y, 4),
                ("hp", "生命值", hp_addr, hp, 16),
                ("sat", "饱食度", sat_addr, sat, 16),
            ] {
                let Some(value) = target else { continue };
                let before = self
                    .mem
                    .read(addr, len)
                    .ok()
                    .filter(|bytes| bytes.len() == len)
                    .ok_or_else(|| format!("{label}快照不完整，未写入"))?;
                let mut after = before.clone();
                let size = if len == 4 {
                    after.copy_from_slice(&value.to_le_bytes());
                    4
                } else {
                    for i in [0, 4] {
                        let key = u32::from_le_bytes(before[i + 8..i + 12].try_into().unwrap());
                        after[i..i + 4].copy_from_slice(&(value.to_bits() ^ key).to_le_bytes());
                    }
                    8
                };
                snapshots.push(Snapshot {
                    row,
                    key,
                    label,
                    addr,
                    before,
                    after,
                    size,
                });
            }
        }

        let mut attempted = 0;
        let result = (|| -> Result<(), String> {
            for snapshot in &snapshots {
                attempted += 1;
                self.mem
                    .write(snapshot.addr, &snapshot.after[..snapshot.size])
                    .map_err(|_| format!("{}写入失败", snapshot.label))?;
                changed[snapshot.row].push(snapshot.key);
            }
            for snapshot in &snapshots {
                if !self
                    .mem
                    .read(snapshot.addr, snapshot.after.len())
                    .is_ok_and(|raw| raw == snapshot.after)
                {
                    return Err(format!("{}读回不一致", snapshot.label));
                }
            }
            Ok(())
        })();
        if let Err(error) = result {
            for snapshot in snapshots[..attempted].iter().rev() {
                let _ = self
                    .mem
                    .write(snapshot.addr, &snapshot.before[..snapshot.size]);
            }
            let restored = snapshots.iter().all(|snapshot| {
                self.mem
                    .read(snapshot.addr, snapshot.before.len())
                    .is_ok_and(|raw| raw == snapshot.before)
            });
            return Err(if restored {
                format!("{error}，已核对原值")
            } else {
                format!("{error}，无法确认原值已恢复")
            });
        }
        Ok(changed)
    }

    /// `write_timer(seconds)` —— 写红门波次倒计时，写后回读确认。
    ///
    /// 原实现会先挂起进程再写；这里直接写一个 float 并立刻回读，
    /// 差值超过 0.05 就算失败 —— 游戏下一帧可能把它改回去，
    /// 所以「写进去了」不等于「游戏接受了」。
    pub fn write_timer_seconds(&mut self, seconds: f32) -> Option<f32> {
        if !seconds.is_finite() || seconds < 0.0 {
            return None;
        }
        let pointer = self.read_i32(self.base.wrapping_add(self.reads.waves))?;
        if pointer <= offsets::MIN_PLAUSIBLE_POINTER {
            return None;
        }
        let address = (pointer as u32).wrapping_add(offsets::V1_TIMER_PTR);
        let before = self.read_f32(address)?;
        if !before.is_finite() || before < 0.0 {
            return None;
        }
        self.mem.write(address, &seconds.to_le_bytes()).ok()?;
        let immediate = self.read_f32(address)?;
        if (immediate - seconds).abs() > 0.05 {
            return None;
        }
        Some(immediate)
    }

    /// 写玩家设定速度。只写源值（+0x158），帧缓存交给游戏自己刷新。
    ///
    /// 返回写入后回读到的源值 —— 调用方必须拿它和期望值比对。
    pub fn write_game_speed(&mut self, address: u32, speed: f32) -> Option<f32> {
        self.mem
            .write(
                address.wrapping_add(game_offsets::SPEED_SOURCE),
                &speed.to_le_bytes(),
            )
            .ok()?;
        // Confirm the selected value immediately. The active rate follows on a game frame.
        self.read_game_speed(address).map(|(_, source)| source)
    }
}

/// 昼夜时间对象（`DayTime`）用的偏移。源码 1004-1021 行。
pub mod time_offsets {
    /// DayTime 的虚表 RVA。用它扫堆来定位对象，不靠固定地址。
    pub const V1_DAYTIME_VTABLE_RVA: u32 = 0xB9B828;
    /// +0xBC 起是 u32 天数，紧跟 7 个 f32
    pub const DAY_COUNT: u32 = 0xBC;
    pub const CURRENT: u32 = 0xC0;
    pub const SPAN: u32 = 0x20;
    pub const MAX_CYCLE: f32 = 36000.0;
    pub const MAX_DAY_COUNT: u32 = 100_000_000;
}

/// 一次昼夜快照。字段名与原实现一致。
#[derive(Debug, Clone, PartialEq)]
pub struct TimeState {
    pub day_count: u32,
    /// 当前时刻（秒）
    pub current: f32,
    pub cycle: f32,
    pub phase: &'static str,
    pub day_end: f32,
    pub sunset_mid: f32,
    pub night_begin: f32,
    pub night_end: f32,
    pub sunrise_mid: f32,
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// `_is_time_day_candidate`：确认一个地址真的是 DayTime 对象。
    ///
    /// 只看 7 个浮点的合理性：有限、边界为正且单调、周期在合理范围。
    /// 堆里会有很多值恰好等于虚表指针，只有这一组约束能筛掉它们。
    pub fn is_daytime_candidate(&self, address: u32, vtable: u32) -> bool {
        if self.read_i32(address) != Some(vtable as i32) {
            return false;
        }
        let Ok(raw) = self
            .mem
            .read(address.wrapping_add(time_offsets::CURRENT), 0x1C)
        else {
            return false;
        };
        let mut values = [0f32; 7];
        for (index, slot) in values.iter_mut().enumerate() {
            let start = index * 4;
            *slot =
                f32::from_le_bytes([raw[start], raw[start + 1], raw[start + 2], raw[start + 3]]);
        }
        if values.iter().any(|value| !value.is_finite()) {
            return false;
        }
        let (current, cycle) = (values[0], values[6]);
        let bounds = &values[1..];
        if !(cycle > 1.0 && cycle <= time_offsets::MAX_CYCLE) {
            return false;
        }
        if current < -0.5 || current > cycle + 0.5 {
            return false;
        }
        if bounds.iter().any(|value| *value <= 0.0) {
            return false;
        }
        bounds.windows(2).all(|pair| pair[0] <= pair[1])
    }

    /// `_read_time_control_state` 的时间部分。
    pub fn read_time_state(&self, daytime: u32) -> Option<TimeState> {
        let raw = self
            .mem
            .read(
                daytime.wrapping_add(time_offsets::DAY_COUNT),
                time_offsets::SPAN as usize,
            )
            .ok()?;
        let day_count = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
        if day_count > time_offsets::MAX_DAY_COUNT {
            return None;
        }
        let mut values = [0f32; 7];
        for (index, slot) in values.iter_mut().enumerate() {
            let start = 4 + index * 4;
            *slot =
                f32::from_le_bytes([raw[start], raw[start + 1], raw[start + 2], raw[start + 3]]);
        }
        if values.iter().any(|value| !value.is_finite()) {
            return None;
        }
        let [current, day_end, sunset_mid, night_begin, night_end, sunrise_mid, cycle] = values;
        let bounds = [
            day_end,
            sunset_mid,
            night_begin,
            night_end,
            sunrise_mid,
            cycle,
        ];
        if cycle <= 1.0 || cycle > time_offsets::MAX_CYCLE {
            return None;
        }
        if current < -0.5 || current > cycle + 0.5 {
            return None;
        }
        if bounds.iter().any(|value| *value <= 0.0) || !bounds.windows(2).all(|p| p[0] <= p[1]) {
            return None;
        }
        let phase = if current < day_end {
            "白天"
        } else if current < night_begin {
            "黄昏"
        } else if current < night_end {
            "夜晚"
        } else {
            "黎明"
        };
        Some(TimeState {
            day_count,
            current,
            cycle,
            phase,
            day_end,
            sunset_mid,
            night_begin,
            night_end,
            sunrise_mid,
        })
    }

    /// 写入昼夜时刻。写后必须回读确认 —— 游戏可能拒绝（不在存档内、对象已失效）。
    pub fn write_time(&mut self, daytime: u32, seconds: f32) -> Option<f32> {
        self.mem
            .write(
                daytime.wrapping_add(time_offsets::CURRENT),
                &seconds.to_le_bytes(),
            )
            .ok()?;
        // A delay here compares the target with a later frame at the new speed.
        let state = self.read_time_state(daytime)?;
        Some(state.current)
    }
}

mod inventory;
use inventory::decode_item_id;
pub use inventory::{item_by_index, InventoryRead, ItemTable};

/// 一个物品槽。
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Bounds from the original vector, even when some records are unusable.
    pub table: ItemTable,
    pub index: i32,
    pub slot: u32,
    pub name_en: String,
    /// 已按原实现钳到 >= 0
    pub qty: i32,
    pub dec: i32,
    pub enc: i32,
    /// CraftResource::ShopCount（+0x194），一个包给多少个
    pub shop_qty: i32,
    /// CraftResource::ShopCost（+0x198），一包多少金币
    pub shop_price: i32,
}

impl<'a, M: MemorySource> Game<'a, M> {
    // 物品表和名称的分块、回退读取都要求完整数据，不能把短读当作合法 ID。
    fn read_item_bytes(&self, address: u32, length: usize) -> Option<Vec<u8>> {
        self.peek_bytes(address, length)
    }

    fn read_item_word(&self, address: u32) -> Option<i32> {
        self.peek_i32(address)
    }

    /// `_read_ascii_string`：读 NUL 结尾的 ASCII。
    ///
    /// 非 ASCII 字节返回空串（原实现 `decode('ascii')` 抛异常后返回 `""`），
    /// 不是替换成 `?` —— 这点会影响物品名的判定。
    fn read_ascii_string(&self, addr: i32, max_len: usize) -> String {
        if !valid_runtime_pointer(addr) || max_len == 0 || max_len > 256 {
            return String::new();
        }
        let Some(raw) = self.read_item_bytes(addr as u32, max_len) else {
            return String::new();
        };
        let Some(end) = raw.iter().position(|b| *b == 0) else {
            return String::new(); // Never accept a truncated C-string prefix.
        };
        let slice = &raw[..end];
        if !slice.is_ascii() {
            return String::new();
        }
        String::from_utf8_lossy(slice).into_owned()
    }

    /// `_read_native_string_object`：MSVC `std::string`，SSO 与堆两种形态。
    ///
    /// 关键点是**不能靠前 4 个字节判断存储形态** —— 像 `ww_bee` 这样的短 ID
    /// 数值上恰好像个合法指针。原实现用 capacity(<=15) 判断，这里照抄。
    fn read_native_string_object(&self, address: u32, max_chars: usize) -> String {
        // 单独读取某个资源时也只取一次字符串头。旧版本和分段样本继续逐字段读。
        let header = if self.reads.steam == Some(ctw_memory::STEAM_27594712) {
            self.read_item_bytes(address, 24)
        } else {
            None
        };
        let word = |offset: usize| match &header {
            Some(bytes) => i32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()),
            None => self
                .read_item_word(address.wrapping_add(offset as u32))
                .unwrap_or(0),
        };
        let size = word(0x10);
        let capacity = word(0x14);
        if size < 0 || size as usize > max_chars || capacity < size {
            return String::new();
        }
        let length = std::cmp::max(1, size) as usize;
        let data = if capacity <= 15 {
            if let Some(header) = &header {
                return Self::decode_native_string(&header[..length]);
            }
            address
        } else {
            let pointer = word(0);
            if !valid_runtime_pointer(pointer) {
                return String::new();
            }
            pointer as u32
        };
        self.read_item_bytes(data, length)
            .map(|raw| Self::decode_native_string(&raw))
            .unwrap_or_default()
    }

    fn decode_native_string(raw: &[u8]) -> String {
        let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        // 原实现用 decode("ascii","ignore")，坏字节直接丢弃，不返回空串
        let text: String = raw[..end]
            .iter()
            .filter(|b| b.is_ascii())
            .map(|b| *b as char)
            .collect();
        text.trim().to_lowercase()
    }

    // A declared string is authoritative. Reinterpreting an invalid/truncated
    // heap name as inline bytes can turn one mod ID into a different item.
    fn read_item_name(&self, slot: u32, offset: u32) -> String {
        let Some(address) = slot.checked_add(offset) else {
            return String::new();
        };
        let header = self.read_item_bytes(address, 24);
        let word = |at: usize| match &header {
            Some(data) => Some(u32::from_le_bytes(data[at..at + 4].try_into().ok()?)),
            None => self
                .read_item_word(address.checked_add(at as u32)?)
                .map(|v| v as u32),
        };
        let size = word(16).map(|n| n as usize);
        let capacity = word(20).map(|n| n as usize);
        if let Some(cap) = capacity.filter(|&c| c != 0) {
            let Some(len) =
                size.filter(|&n| (1..=item_offsets::MAX_ID_BYTES).contains(&n) && n <= cap)
            else {
                return String::new();
            };
            let ptr = if cap <= 15 {
                if let Some(h) = header.as_deref() {
                    return decode_item_id(&h[..len]);
                }
                address
            } else {
                let Some(p) = word(0).filter(|&p| valid_runtime_pointer(p as i32)) else {
                    return String::new();
                };
                p
            };
            return self
                .read_item_bytes(ptr, len)
                .map(|b| decode_item_id(&b))
                .unwrap_or_default();
        }
        // Old recordings also use a raw pointer or a fixed C-string. Keep
        // these fallbacks narrow, especially for incomplete native headers.
        if capacity.is_none() && size.is_some_and(|n| n > 0) {
            return String::new();
        }
        let legacy = |s: &str| {
            s.len() >= 2
                && s.as_bytes()[0].is_ascii_alphabetic()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        };
        if let Some(ptr) = word(0).filter(|&p| valid_runtime_pointer(p as i32)) {
            let name = self.read_ascii_string(ptr as i32, 32);
            if legacy(&name) {
                return name;
            }
        }
        let name = self.read_ascii_string(address as i32, 16);
        if legacy(&name) {
            name
        } else {
            String::new()
        }
    }

    /// 从本次读取的完整资源记录解析名称。空项交给原有的三级回退。
    fn item_names_in_block(&self, block: &[u8]) -> Vec<String> {
        let stride = self.reads.resource_size as usize;
        let mut names = vec![String::new(); block.len() / stride];
        let mut heap = Vec::new();
        for (index, row) in block.chunks_exact(stride).enumerate() {
            let header = &row[item_offsets::NAME_EN as usize..];
            let size = i32::from_le_bytes(header[16..20].try_into().unwrap());
            let capacity = i32::from_le_bytes(header[20..24].try_into().unwrap());
            if !(1..=item_offsets::MAX_ID_BYTES as i32).contains(&size) || capacity < size {
                continue;
            }
            if capacity <= 15 {
                names[index] = decode_item_id(&header[..size as usize]);
            } else {
                let ptr = u32::from_le_bytes(header[..4].try_into().unwrap());
                if valid_runtime_pointer(ptr as i32) {
                    heap.push((ptr, ptr + size as u32, index));
                }
            }
        }

        // 只合并同一页内相邻的名称，按原记录下标放回。分段样本可能
        // 不允许跨越两个名称所在的区域，此时逐个按声明的长度读取。
        heap.sort_unstable();
        for group in heap.chunk_by(|a, b| a.0 / 4096 == b.0 / 4096 && b.0 <= a.1 + 64) {
            let start = group[0].0;
            let end = group.iter().map(|&(_, end, _)| end).max().unwrap();
            let length = (end - start) as usize;
            let bytes = self.read_item_bytes(start, length);
            for &(ptr, end, index) in group {
                if let Some(data) = &bytes {
                    let range = (ptr - start) as usize..(end - start) as usize;
                    names[index] = decode_item_id(&data[range]);
                } else if group.len() > 1 {
                    let len = (end - ptr) as usize;
                    if let Some(raw) = self.read_item_bytes(ptr, len) {
                        names[index] = decode_item_id(&raw);
                    }
                }
            }
        }
        names
    }

    pub fn resource_name(&self, slot: u32) -> String {
        self.read_item_name(slot, item_offsets::NAME_EN)
    }

    /// Only verified, unambiguous rows. Never use Vec positions as resource IDs.
    pub fn read_items(&mut self, exe_path: Option<&str>) -> Result<Vec<Item>, String> {
        self.read_inventory(exe_path).map(|scan| scan.items)
    }

    pub fn read_inventory(&mut self, exe_path: Option<&str>) -> Result<InventoryRead, String> {
        if self.detect_v2(exe_path) {
            return Err("v2 布局的物品扫描尚未移植".to_string());
        }

        let world = self
            .read_item_word(self.base.wrapping_add(self.reads.world))
            .unwrap_or(0);
        if !valid_runtime_pointer(world) {
            return Err("物品管理器指针无效（可能未进入存档）".to_string());
        }
        let world = world as u32;

        let start = self
            .read_item_word(world.wrapping_add(item_offsets::ARR_START))
            .unwrap_or(0);
        let end = self
            .read_item_word(world.wrapping_add(item_offsets::ARR_END))
            .unwrap_or(0);
        if !valid_runtime_pointer(start) || !valid_runtime_pointer(end) {
            return Err("物品数组结构无效".to_string());
        }
        let span = (end as u32)
            .checked_sub(start as u32)
            .ok_or("物品数组范围无效")?;
        if span == 0 && self.reads.steam.is_some() {
            return Err("当前世界的资源目录尚未加载".to_string());
        }
        let stride = self.reads.resource_size;
        if stride == 0 || span % stride != 0 {
            return Err("物品记录长度与当前构建不符".into());
        }
        let count = span / stride;
        if count > item_offsets::MAX_SLOTS {
            return Err(format!("物品数组长度异常：{count} 个槽"));
        }

        const BLOCK_SLOTS: u32 = 128;
        let batched = self.reads.steam == Some(ctw_memory::STEAM_27594712)
            && stride >= item_offsets::NAME_EN + 24;
        let table = ItemTable {
            start: start as u32,
            count,
            stride,
        };
        let mut scan = InventoryRead::new(table);
        let mut names_seen = std::collections::HashSet::new();
        let mut conflicts = std::collections::HashSet::new();
        let mut block = None;
        let mut names = Vec::new().into_iter();
        for index in 0..count {
            let slot = (start as u32).wrapping_add(index.wrapping_mul(stride));
            let within = index % BLOCK_SLOTS;
            if batched && within == 0 {
                // 仅当前调用持有这一块。整块不可读或被截断时，沿用逐字段读取。
                let length = ((count - index).min(BLOCK_SLOTS) * stride) as usize;
                block = self.read_item_bytes(slot, length);
                names = block
                    .as_deref()
                    .map(|data| self.item_names_in_block(data))
                    .unwrap_or_default()
                    .into_iter();
            }
            // Always consume this slot's batched name, even if its ID is invalid.
            let parsed = names.next();
            let field = |offset: u32| -> Option<i32> {
                if let Some(data) = &block {
                    let start = (within * stride) as usize;
                    let row = &data[start..start + stride as usize];
                    let pos = offset as usize;
                    Some(i32::from_le_bytes(row.get(pos..pos + 4)?.try_into().ok()?))
                } else {
                    self.read_item_word(slot.wrapping_add(offset))
                }
            };
            if field(item_offsets::RESOURCE_ID) != Some(index as i32) {
                scan.invalid_index += 1;
                scan.note(index);
                continue;
            }
            let name_en = parsed
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| self.resource_name(slot));
            if name_en.is_empty() {
                scan.invalid_name += 1;
                scan.note(index);
                continue;
            }
            let key = name_en.to_ascii_lowercase();
            if !names_seen.insert(key.clone()) {
                conflicts.insert(key);
            }
            let (Some(dec), Some(enc)) =
                (field(item_offsets::COUNT_DEC), field(self.reads.count_key))
            else {
                scan.unreadable_quantity += 1;
                scan.note(index);
                continue;
            };
            let qty = (enc ^ dec).max(0);
            scan.items.push(Item {
                table,
                index: index as i32,
                slot,
                name_en,
                qty,
                dec,
                enc,
                shop_qty: field(self.reads.shop).unwrap_or(0),
                shop_price: field(self.reads.shop + 4).unwrap_or(0),
            });
        }
        if self.reads.steam.is_some() {
            if self.read_item_word(self.base.wrapping_add(self.reads.world)) != Some(world as i32)
                || self.read_item_word(world + item_offsets::ARR_START) != Some(start)
                || self.read_item_word(world + item_offsets::ARR_END) != Some(end)
            {
                return Err("读取过程中资源表发生变化，请刷新".into());
            }
        }
        scan.finish(&conflicts, self.reads.steam.is_some())
    }
}

#[cfg(test)]
mod item_read_tests;

/// 矮人（Worker）扫描用的偏移。
pub mod dwarf_offsets {
    /// 矮人管理器：`base + 0xDC3614`（源码 17009 行）
    pub const V1_DWARF_MGR: u32 = 0xDC3614;
    /// 管理器里是一对 vector 指针：start / end
    pub const V1_VEC_START: u32 = 0x40;
    pub const V1_VEC_END: u32 = 0x44;
    pub const DWARF_X: u32 = 0x428;
    pub const DWARF_Y: u32 = 0x42C;
    pub const DWARF_GENDER: u32 = 0x68;
    pub const DWARF_NAME_INDEX: u32 = 0x18C;
    /// 生命值：两副本加密浮点 + 两把密钥（+0/+4/+8/+12）
    pub const DWARF_HP_SECURE: u32 = 0x190;
    /// 饱食度：同样的结构
    pub const DWARF_SAT_SECURE: u32 = 0x1A4;
    /// 生命上限：同样的双副本加密结构（源码 19207 行，v1 用 +0x1C0）
    pub const DWARF_MAX_HP_SECURE: u32 = 0x1C0;
    pub const MAX_DWARVES: u32 = 256;
    pub const COORD_MIN: f32 = -5000.0;
    pub const COORD_MAX: f32 = 100000.0;
}

#[derive(Default)]
pub struct DwarfRoster {
    pub rows: Vec<Dwarf>,
    pub invalid_entries: usize,
    pub invalid_positions: usize,
    pub invalid_attributes: usize,
}

impl DwarfRoster {
    pub fn skipped(&self) -> usize {
        self.invalid_entries + self.invalid_positions + self.invalid_attributes
    }

    pub fn summary(&self) -> String {
        if self.skipped() == 0 {
            return format!("已确认 {} 位矮人", self.rows.len());
        }
        format!(
            "已确认 {} 位矮人，另有 {} 条记录未确认（无效或重复 {}，坐标 {}，属性 {}）",
            self.rows.len(),
            self.skipped(),
            self.invalid_entries,
            self.invalid_positions,
            self.invalid_attributes
        )
    }
}

/// 一个活着的 Worker。
#[derive(Debug, Clone, PartialEq)]
pub struct Dwarf {
    pub hero: Option<hero::Hero>,
    pub max_satiety: f32,
    pub index: i32,
    pub address: u32,
    pub name: String,
    pub x: f32,
    pub y: f32,
    /// `None` 表示读不到，**不是 0**。0 血是合法值。
    pub hp: Option<f32>,
    /// 游戏里存的生命上限；没有它就不能算血量比例
    pub max_hp: Option<f32>,
    pub satiety: Option<f32>,
    pub gender: i32,
}

/// `_valid_runtime_pointer`：32 位进程的合法堆地址范围。
///
/// 上界是 `0xFFF00000` 而不是 `0x7FFF0000` —— WOW64 下 2GB 以上的地址是合法的，
/// 早期版本把上界写成 2GB，把所有高地址 Worker 都丢掉了。
pub fn valid_runtime_pointer(value: i32) -> bool {
    (0x10000..0xFFF0_0000).contains(&(value as u32))
}

impl<'a, M: MemorySource> Game<'a, M> {
    /// `_read_secure_float`：两副本加密浮点，两份必须一致才认。
    ///
    /// 游戏在重建角色面板时会把其中一份写成 NaN，只读一份会得到随机值。
    pub fn read_secure_float(&self, addr: u32, min: f32, max: f32, tolerance: f32) -> Option<f32> {
        let a = self.read_i32(addr)?;
        let b = self.read_i32(addr.wrapping_add(4))?;
        let k1 = self.read_i32(addr.wrapping_add(8))?;
        let k2 = self.read_i32(addr.wrapping_add(12))?;
        let first = f32::from_bits((a as u32) ^ (k1 as u32));
        let second = f32::from_bits((b as u32) ^ (k2 as u32));
        if !first.is_finite() || !second.is_finite() {
            return None;
        }
        if first < min || second < min || first > max || second > max {
            return None;
        }
        if (first - second).abs() > tolerance {
            return None;
        }
        Some((first + second) * 0.5)
    }

    /// `_v1_dwarf_name`：用 Worker 里的 `name_index` 查名字表。
    fn dwarf_name(&self, worker: u32, gender: i32) -> String {
        let Some(index) = self.read_i32(worker.wrapping_add(dwarf_offsets::DWARF_NAME_INDEX))
        else {
            return String::new();
        };
        let table: &[&str] = if gender == 0 {
            &names::MALE_NAMES
        } else {
            &names::FEMALE_NAMES
        };
        if index >= 0 && (index as usize) < table.len() {
            table[index as usize].to_string()
        } else {
            String::new()
        }
    }

    /// `scan_dwarves()`（v1 路径）—— 返回当前存活的 Worker 列表。
    ///
    /// 返回 `Err` 表示**列表本身读不到**（管理器无效、vector 结构异常），
    /// 与"列表为空"是两件事 —— 原实现也是分开报的。
    pub fn read_dwarves(&mut self, exe_path: Option<&str>) -> Result<Vec<Dwarf>, String> {
        let roster = self.read_dwarf_roster(exe_path)?;
        if roster.skipped() > 0 {
            return Err(roster.summary());
        }
        Ok(roster.rows)
    }

    /// Preserve verified rows for the UI without reporting a partial count as a full population.
    pub fn read_dwarf_roster(&mut self, exe_path: Option<&str>) -> Result<DwarfRoster, String> {
        if self.detect_v2(exe_path) {
            return Err("v2 布局的矮人扫描尚未移植".to_string());
        }
        let source = self
            .base
            .checked_add(self.reads.workers)
            .ok_or("矮人管理器地址无效")?;
        let manager = self
            .peek_i32(source)
            .filter(|p| valid_runtime_pointer(*p))
            .ok_or("矮人管理器不可读，请确认已进入存档")? as u32;
        let bounds = |game: &Self| -> Result<(u32, u32), String> {
            let start = game
                .peek_i32(manager + dwarf_offsets::V1_VEC_START)
                .ok_or("矮人名单起点不可读")?;
            let end = game
                .peek_i32(manager + dwarf_offsets::V1_VEC_END)
                .ok_or("矮人名单终点不可读")?;
            if !valid_runtime_pointer(start) || !valid_runtime_pointer(end) {
                return Err("矮人列表结构无效（可能正在切换存档）".into());
            }
            Ok((start as u32, end as u32))
        };
        let (start, end) = bounds(self)?;
        let span = end
            .checked_sub(start)
            .filter(|len| len % 4 == 0 && len / 4 <= dwarf_offsets::MAX_DWARVES)
            .ok_or("矮人列表长度异常")?;
        let entries = |game: &Self| -> Result<Vec<u8>, String> {
            if span == 0 {
                return Ok(Vec::new());
            }
            game.peek_bytes(start, span as usize)
                .filter(|b| b.len() == span as usize)
                .ok_or_else(|| "矮人名单不完整，请刷新".into())
        };
        let raw = entries(self)?;
        let mut roster = DwarfRoster::default();
        let mut seen = std::collections::HashSet::new();
        for (i, chunk) in raw.chunks_exact(4).enumerate() {
            let address = i32::from_le_bytes(chunk.try_into().unwrap());
            if !valid_runtime_pointer(address) || !seen.insert(address) {
                roster.invalid_entries += 1;
                continue;
            }
            let worker = address as u32;

            let (x, y) = match (
                self.read_f32(worker.wrapping_add(dwarf_offsets::DWARF_X)),
                self.read_f32(worker.wrapping_add(dwarf_offsets::DWARF_Y)),
            ) {
                (Some(x), Some(y)) => (x, y),
                _ => {
                    roster.invalid_positions += 1;
                    continue;
                }
            };
            if !x.is_finite()
                || !y.is_finite()
                || x < dwarf_offsets::COORD_MIN
                || x > dwarf_offsets::COORD_MAX
                || y < dwarf_offsets::COORD_MIN
                || y > dwarf_offsets::COORD_MAX
            {
                roster.invalid_positions += 1;
                continue;
            }

            let gender = self
                .read_i32(worker.wrapping_add(self.reads.gender))
                .unwrap_or(-1);
            if !(0..=0xFF).contains(&gender) {
                roster.invalid_attributes += 1;
                continue;
            }

            let hero = self.recruited_hero(worker);
            let max_satiety = self.satiety_limit(worker);
            let hp_ceiling = if hero.is_some() { 100_000. } else { 100. };
            let hp = self.read_secure_float(
                worker.wrapping_add(dwarf_offsets::DWARF_HP_SECURE),
                0.0, hp_ceiling, 0.05,
            );
            let max_hp = self.read_secure_float(
                worker.wrapping_add(dwarf_offsets::DWARF_MAX_HP_SECURE),
                1.0, hp_ceiling, 0.05,
            );
            let satiety = self.read_secure_float(
                worker.wrapping_add(dwarf_offsets::DWARF_SAT_SECURE),
                0.0, max_satiety+0.01, 0.01,
            );
            let name = hero.map(|v|v.title.to_owned()).unwrap_or_else(||self.dwarf_name(worker, gender));

            // 原实现的判定：当前生命和上限都读到了，且 0 <= hp <= max_hp、max_hp > 0
            // 才算有效；否则整对作废（显示「—」），绝不拿 0 顶替。
            let (hp, max_hp) = match (hp, max_hp) {
                (Some(value), Some(limit)) if limit > 0.0 && value >= 0.0 && value <= limit => {
                    (Some(value), Some(limit))
                }
                _ => (None, None),
            };

            roster.rows.push(Dwarf {
                hero,
                max_satiety,
                index: i as i32,
                address: worker,
                name,
                x,
                y,
                hp,
                max_hp,
                satiety,
                gender,
            });
        }
        if entries(self)? != raw
            || bounds(self)? != (start, end)
            || self.peek_i32(source) != Some(manager as i32)
        {
            return Err("读取期间矮人名单已变化，请刷新".into());
        }
        Ok(roster)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemError, MemorySource, MockMemory};

    /// 简易 SHA-256，只给 cave 对拍测试用（不引第三方依赖）。
    fn sha256_hex(data: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let mut message = data.to_vec();
        let bit_len = (data.len() as u64) * 8;
        message.push(0x80);
        while message.len() % 64 != 56 {
            message.push(0);
        }
        message.extend_from_slice(&bit_len.to_be_bytes());
        for block in message.chunks(64) {
            let mut w = [0u32; 64];
            for index in 0..16 {
                w[index] = u32::from_be_bytes([
                    block[index * 4],
                    block[index * 4 + 1],
                    block[index * 4 + 2],
                    block[index * 4 + 3],
                ]);
            }
            for index in 16..64 {
                let s0 = w[index - 15].rotate_right(7)
                    ^ w[index - 15].rotate_right(18)
                    ^ (w[index - 15] >> 3);
                let s1 = w[index - 2].rotate_right(17)
                    ^ w[index - 2].rotate_right(19)
                    ^ (w[index - 2] >> 10);
                w[index] = w[index - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[index - 7])
                    .wrapping_add(s1);
            }
            let (mut a, mut b, mut c, mut d) = (h[0], h[1], h[2], h[3]);
            let (mut e, mut f, mut g, mut hh) = (h[4], h[5], h[6], h[7]);
            for index in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let temp1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[index])
                    .wrapping_add(w[index]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let temp2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(temp1);
                d = c;
                c = b;
                b = a;
                a = temp1.wrapping_add(temp2);
            }
            h[0] = h[0].wrapping_add(a);
            h[1] = h[1].wrapping_add(b);
            h[2] = h[2].wrapping_add(c);
            h[3] = h[3].wrapping_add(d);
            h[4] = h[4].wrapping_add(e);
            h[5] = h[5].wrapping_add(f);
            h[6] = h[6].wrapping_add(g);
            h[7] = h[7].wrapping_add(hh);
        }
        h.iter().map(|value| format!("{value:08x}")).collect()
    }

    /// code cave 必须和 Python 版逐字节一致。
    ///
    /// 期望值是 `_build_wave_portal_code` 在同样基址下导出的 sha256，
    /// 由 `docs/rust-port/tools/verify_cave_relocations.py` 核对过。
    #[test]
    fn cave_matches_python_oracle() {
        let cases: [(u32, u32, &str); 3] = [
            (
                0,
                0,
                "24d7adf18c92f607527ec39deb79dd2eb0ab8428a761efb3ea698528b71c430f",
            ),
            (
                0x7E0000,
                0x22C0000,
                "ec3abe2d4ad4a7e306b1e96daffc5214671f7f53cffbd61376455005fdc8f074",
            ),
            (
                0x12340000,
                0x2340000,
                "f6dd1905df3409131f9a363925329c57a3d489001664ce56420f3c68d6704cc6",
            ),
        ];
        for (module_base, cave_base, expected) in cases {
            let code = cave::build_cave(module_base, cave_base);
            assert_eq!(
                code.len(),
                cave::CAVE_LEN,
                "长度不对 {module_base:#x}/{cave_base:#x}"
            );
            assert_eq!(
                sha256_hex(&code),
                expected,
                "cave 内容不一致 {module_base:#x}/{cave_base:#x}"
            );
        }
    }

    /// 入口标签必须是 cave_base + 固定偏移。
    #[test]
    fn cave_labels_are_cave_relative() {
        let base = 0x22C0000u32;
        assert_eq!(cave::label_address(base, "update"), Some(base));
        assert_eq!(
            cave::label_address(base, "personal_tick"),
            Some(base + 0x1350)
        );
        assert_eq!(cave::label_address(base, "day_close"), Some(base + 0x1133));
        assert_eq!(cave::label_address(base, "不存在"), None);
        assert_eq!(cave::DATA_OFFSET, 0x1800);
    }

    /// 简单的可写镜像，够这些测试用。
    struct Image(Vec<u8>);

    struct BuiltImage {
        image: Image,
        build: u32,
    }

    impl BuiltImage {
        fn new(size: usize, build: u32) -> Self {
            Self {
                image: Image::new(size),
                build,
            }
        }
        fn put_u32(&mut self, offset: usize, value: u32) {
            self.image.put_u32(offset, value);
        }
    }

    impl Image {
        fn new(size: usize) -> Self {
            Image(vec![0u8; size])
        }
        fn put_u32(&mut self, offset: usize, value: u32) {
            self.0[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
    }

    impl MemorySource for Image {
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            let start = addr as usize;
            if start + len > self.0.len() {
                return Err(MemError::Unmapped { addr, len });
            }
            Ok(self.0[start..start + len].to_vec())
        }
        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            let start = addr as usize;
            if start + bytes.len() > self.0.len() {
                return Err(MemError::Unmapped {
                    addr,
                    len: bytes.len(),
                });
            }
            self.0[start..start + bytes.len()].copy_from_slice(bytes);
            Ok(())
        }
    }

    impl MemorySource for BuiltImage {
        fn read_build(&self) -> Option<u32> {
            Some(self.build)
        }
        fn read(&self, addr: u32, len: usize) -> ctw_memory::Result<Vec<u8>> {
            self.image.read(addr, len)
        }
        fn write(&mut self, addr: u32, bytes: &[u8]) -> ctw_memory::Result<()> {
            self.image.write(addr, bytes)
        }
    }

    const BASE: u32 = 0x400000;

    #[test]
    fn v1_gold_is_key_xor_enc() {
        let mut image = Image::new(0x120_0000);
        // base + 0xDE3BB0 -> mgr
        let mgr = 0x600000u32;
        image.put_u32((BASE + offsets::V1_GOLD_MGR) as usize, mgr);
        // mgr + 0x1C -> object
        let object = 0x620000u32;
        image.put_u32((mgr + offsets::V1_GOLD_MGR_OBJ) as usize, object);
        // object + enc / key
        image.put_u32((object + offsets::V1_GOLD_ENC) as usize, 0x0000_1234);
        image.put_u32((object + offsets::V1_GOLD_KEY) as usize, 0x0000_0F0F);

        let mut game = Game::new(&mut image, BASE);
        let gold = game
            .read_gold(Some("D:\\Steam\\CraftTheWorld.exe"))
            .unwrap();
        assert_eq!(gold, 0x1234 ^ 0x0F0F);
        assert_eq!(game.layout.v2, Some(false), "steam 路径必须判成 v1");
    }

    #[test]
    fn v2_gold_reads_from_resource_array() {
        let mut image = Image::new(0x120_0000);
        let mgr = 0x500000u32;
        image.put_u32((BASE + offsets::V2_RESOURCE_MGR) as usize, mgr);
        let start = 0x700000u32;
        image.put_u32((mgr + offsets::V2_RES_ARR_BASE) as usize, start);
        image.put_u32((mgr + offsets::V2_RES_ARR_END) as usize, start + 0x1000);

        let gold_ptr = start + offsets::V2_GOLD_INDEX * offsets::V2_RES_ELEM_SIZE;
        image.put_u32((gold_ptr + offsets::V2_GOLD_KEY) as usize, 0x00AB_CDEF);
        image.put_u32((gold_ptr + offsets::V2_GOLD_ENC) as usize, 0x0000_0001);

        let mut game = Game::new(&mut image, BASE);
        let gold = game.read_gold(Some("C:\\Games\\dragon.exe")).unwrap();
        assert_eq!(gold, 0x00AB_CDEF ^ 1);
        assert_eq!(game.layout.v2, Some(true));
    }

    #[test]
    fn v2_detected_by_structure_when_path_unknown() {
        let mut image = Image::new(0x120_0000);
        let mgr = 0x500000u32;
        image.put_u32((BASE + offsets::V2_RESOURCE_MGR) as usize, mgr);
        image.put_u32((mgr + offsets::V2_RES_ARR_BASE) as usize, 0x700000);
        image.put_u32((mgr + offsets::V2_RES_ARR_END) as usize, 0x701000);

        let mut game = Game::new(&mut image, BASE);
        assert!(game.detect_v2(None), "数组首尾有效就判 v2");
    }

    #[test]
    fn recognized_steam_xp_writes_use_the_build_specific_level_pointer() {
        let object = 0x600000u32;
        let mut image = BuiltImage::new(0x1300000, ctw_memory::STEAM_27501645);
        let layout = read_layout::ReadLayout::for_build(Some(ctw_memory::STEAM_27501645));
        image.put_u32((BASE + layout.levels) as usize, object);
        image.put_u32((object + offsets::XP_VALUE) as usize, 150);
        image.put_u32((object + offsets::XP_LEVEL) as usize, 2);
        image.put_u32((object + offsets::XP_TABLE) as usize, 0);

        let mut game = Game::new(&mut image, BASE);
        game.write_xp(175, None).unwrap();
        assert_eq!(game.peek_i32(object + offsets::XP_VALUE), Some(175));
    }

    #[test]
    fn missing_pointer_returns_none_not_zero() {
        let mut image = Image::new(0x120_0000); // 全 0：mgr 读出来是 0
        let mut game = Game::new(&mut image, BASE);
        assert_eq!(game.read_gold(Some("crafttheworld.exe")), None);
    }

    #[test]
    fn all_item_quantity_details_match_the_successful_write_snapshot() {
        let mut image = Image::new(0x120_0000);
        let manager = 0x600000u32;
        let first_slot = 0x700000u32;
        image.put_u32((BASE + item_offsets::V1_WORLD) as usize, manager);
        image.put_u32((manager + item_offsets::ARR_START) as usize, first_slot);
        image.put_u32(
            (manager + item_offsets::ARR_END) as usize,
            first_slot + item_offsets::SLOT_SIZE,
        );
        image.put_u32((first_slot + item_offsets::RESOURCE_ID) as usize, 0);
        image.0[(first_slot + item_offsets::NAME_EN) as usize..][..5].copy_from_slice(b"Wood\0");
        let key1 = 0x1234i32;
        let key2 = 0x5678i32;
        let before = 17i32;
        image.put_u32((first_slot + item_qty_offsets::ENC1) as usize, key1 as u32);
        image.put_u32((first_slot + item_qty_offsets::ENC2) as usize, key2 as u32);
        image.put_u32(
            (first_slot + item_qty_offsets::DEC1) as usize,
            (key1 ^ before) as u32,
        );
        image.put_u32(
            (first_slot + item_qty_offsets::DEC2) as usize,
            (key2 ^ before) as u32,
        );

        let mut game = Game::new(&mut image, BASE);
        let (changes, written, skipped) = game
            .set_all_item_quantities_detailed(Some("crafttheworld.exe"), 91)
            .unwrap();

        assert_eq!(
            changes,
            vec![ItemQuantityChange {
                name_en: "Wood".to_string(),
                before,
                after: 91,
            }]
        );
        assert_eq!((written, skipped), (1, 0));
        assert_eq!(
            game.read_i32(first_slot + item_qty_offsets::DEC1).unwrap() ^ key1,
            91
        );
        assert_eq!(
            game.read_i32(first_slot + item_qty_offsets::DEC2).unwrap() ^ key2,
            91
        );

        assert_eq!(
            game.set_all_item_quantities(Some("crafttheworld.exe"), 91)
                .unwrap(),
            (1, 0)
        );
    }

    #[test]
    fn atomic_item_batch_restores_earlier_slots_when_a_later_slot_fails() {
        let first_slot = 0x1000;
        let second_slot = 0x2000;
        let key1: i32 = 0x1234;
        let key2: i32 = 0x5678;
        let original: i32 = 17;
        let mut first = vec![0; 0x1F0];
        first[item_qty_offsets::ENC1 as usize..item_qty_offsets::ENC1 as usize + 4]
            .copy_from_slice(&key1.to_le_bytes());
        first[item_qty_offsets::ENC2 as usize..item_qty_offsets::ENC2 as usize + 4]
            .copy_from_slice(&key2.to_le_bytes());
        first[item_qty_offsets::DEC1 as usize..item_qty_offsets::DEC1 as usize + 4]
            .copy_from_slice(&(key1 ^ original).to_le_bytes());
        first[item_qty_offsets::DEC2 as usize..item_qty_offsets::DEC2 as usize + 4]
            .copy_from_slice(&(key2 ^ original).to_le_bytes());

        // 第二槽只映射到 ENC1；缺少 ENC2 时其写入必须失败。
        let second = vec![0; item_qty_offsets::ENC1 as usize + 4];
        let mut memory = MockMemory::new();
        memory.map(first_slot, first).map(second_slot, second);

        let mut game = Game::new(&mut memory, 0);
        let result = game.write_item_quantities_atomic(&[(first_slot, 91), (second_slot, 42)]);

        assert!(result.is_err());
        let restored1 = game.read_i32(first_slot + item_qty_offsets::DEC1).unwrap() ^ key1;
        let restored2 = game.read_i32(first_slot + item_qty_offsets::DEC2).unwrap() ^ key2;
        assert_eq!((restored1, restored2), (original, original));
    }

    #[test]
    fn atomic_item_batch_writes_and_reads_back_both_quantity_copies() {
        let first_slot = 0x1000;
        let second_slot = 0x2000;
        let slots = [
            (first_slot, 0x1234i32, 0x5678i32, 17i32),
            (second_slot, 0x2345, 0x6789, 29),
        ];
        let mut memory = MockMemory::new();
        for (slot, key1, key2, original) in slots {
            let mut bytes = vec![0; 0x1F0];
            bytes[item_qty_offsets::ENC1 as usize..item_qty_offsets::ENC1 as usize + 4]
                .copy_from_slice(&key1.to_le_bytes());
            bytes[item_qty_offsets::ENC2 as usize..item_qty_offsets::ENC2 as usize + 4]
                .copy_from_slice(&key2.to_le_bytes());
            bytes[item_qty_offsets::DEC1 as usize..item_qty_offsets::DEC1 as usize + 4]
                .copy_from_slice(&(key1 ^ original).to_le_bytes());
            bytes[item_qty_offsets::DEC2 as usize..item_qty_offsets::DEC2 as usize + 4]
                .copy_from_slice(&(key2 ^ original).to_le_bytes());
            memory.map(slot, bytes);
        }

        let mut game = Game::new(&mut memory, 0);
        let results = game
            .write_item_quantities_atomic(&[(first_slot, 91), (second_slot, 42)])
            .unwrap();

        assert_eq!(results, vec![(17, 91), (29, 42)]);
        for (slot, key1, key2, _, expected) in [
            (first_slot, 0x1234i32, 0x5678i32, 17, 91),
            (second_slot, 0x2345i32, 0x6789i32, 29, 42),
        ] {
            let copy1 = game.read_i32(slot + item_qty_offsets::DEC1).unwrap() ^ key1;
            let copy2 = game.read_i32(slot + item_qty_offsets::DEC2).unwrap() ^ key2;
            assert_eq!((copy1, copy2), (expected, expected));
        }
    }

    #[test]
    fn atomic_item_batch_rejects_duplicate_slots_before_writing() {
        let slot = 0x1000;
        let mut bytes = vec![0; 0x1F0];
        bytes[item_qty_offsets::ENC1 as usize..item_qty_offsets::ENC1 as usize + 4]
            .copy_from_slice(&1i32.to_le_bytes());
        bytes[item_qty_offsets::ENC2 as usize..item_qty_offsets::ENC2 as usize + 4]
            .copy_from_slice(&2i32.to_le_bytes());
        bytes[item_qty_offsets::DEC1 as usize..item_qty_offsets::DEC1 as usize + 4]
            .copy_from_slice(&(1i32 ^ 17).to_le_bytes());
        bytes[item_qty_offsets::DEC2 as usize..item_qty_offsets::DEC2 as usize + 4]
            .copy_from_slice(&(2i32 ^ 17).to_le_bytes());
        let mut memory = MockMemory::new();
        memory.map(slot, bytes);

        let mut game = Game::new(&mut memory, 0);
        assert!(game
            .write_item_quantities_atomic(&[(slot, 20), (slot, 30)])
            .is_err());
        assert_eq!(
            game.read_i32(slot + item_qty_offsets::DEC1).unwrap() ^ 1,
            17
        );
    }

    #[test]
    fn unmapped_read_short_circuits() {
        let mut image = Image::new(0x1000); // 远小于 base+0xDE3BB0
        let mut game = Game::new(&mut image, BASE);
        assert_eq!(game.read_gold(Some("crafttheworld.exe")), None);
    }
}
