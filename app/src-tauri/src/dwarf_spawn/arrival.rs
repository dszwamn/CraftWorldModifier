//! Ordinary residents in Steam 27594712. The main warehouse already owns
//! a deferred state change. UpdateStates consumes that request on a game
//! frame and the portal animation registers the resident in AIManager.
use super::{
    current_world, inline_class, inline_class_bytes, new_worker, read_word, validate_worker,
    validate_worker_count_delta, warehouse_ready, Gender, SpawnRequest, World,
};
use ctw_game::{valid_runtime_pointer, Game};
use ctw_memory::{LiveProcess, MemorySource};
use serde_json::{json, Value};
use std::{
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;
const HOME_INSTANCE: u32 = 0xE9E088;
const HOME_TYPE: u32 = 0xC6CEEC;
const STATE_TYPE: u32 = 0xC6D0C8;
const MANAGER_TYPE: u32 = 0xC4429C;
const WORKER_TYPE: u32 = 0xC8BA48;
const STATE: u32 = 0x270;
const STATES: u32 = 0x298;
const PENDING: u32 = 0x2E0;
const REQUEST: u32 = 0x32A;
const SPAWN_CLASS: u32 = 0x334;
const INFO_BYTES: usize = 60;
const INLINE_STATE: usize = 28;
const ARRIVAL: u32 = 0xB6370E95;
const IDLE: u32 = 0x7C985B03;

fn state_matches(data: &[u8], code: u32, name: &str) -> bool {
    data.len() == INLINE_STATE
        && data[..4] == code.to_le_bytes()
        && inline_class(&data[4..]) == Some(name)
}

fn arrival_state(table: &[u8]) -> Result<Vec<u8>> {
    if table.is_empty() || table.len() > 128 * INFO_BYTES || table.len() % INFO_BYTES != 0 {
        return Err("主仓库状态表长度异常".into());
    }
    let mut matches = table.chunks_exact(INFO_BYTES).filter(|row| {
        state_matches(&row[..28], ARRIVAL, "portaling") && state_matches(&row[32..60], IDLE, "idle")
    });
    match (matches.next(), matches.next()) {
        (Some(row), None) => Ok(row[..28].to_vec()),
        _ => Err("主仓库没有唯一的普通居民到达动作".into()),
    }
}

fn user_home(game: &LiveProcess, world: World) -> Result<u32> {
    world.check(game)?;
    let home = read_word(game, game.base + HOME_INSTANCE)?;
    if !valid_runtime_pointer(home as i32)
        || read_word(game, world.worker_manager)? != game.base + MANAGER_TYPE
        || read_word(game, home)? != game.base + HOME_TYPE
        || read_word(game, home + 0x268)? != game.base + STATE_TYPE
        || read_word(game, home + 0x26C)? != home
        || read_word(game, home + 0x6c)? != world.address
        || inline_class(
            &game
                .read_bytes(home + 0x10, 24)
                .map_err(|e| e.to_string())?,
        ) != Some("home")
    {
        return Err("无法确认本局主仓库，请等地图加载完成".into());
    }
    Ok(home)
}

struct Source {
    world: World,
    home: u32,
    dims: crate::MapDimensions,
    token: String,
}
impl Source {
    fn open(p: &mut LiveProcess) -> Result<Self> {
        if p.read_only_build() != Some(ctw_memory::STEAM_27594712) {
            return Err("当前游戏未匹配居民到达流程".into());
        }
        let base = p.base;
        let dims = crate::map_dimensions(p, base)?;
        let token = crate::world_session::identity(p.pid, base, dims);
        let world = current_world(p)?;
        let home = user_home(p, world)?;
        if dims.1 != world.address || !crate::map_source_unchanged(p, base, dims) {
            return Err("世界已切换，请刷新居民".into());
        }
        Ok(Self {
            world,
            home,
            dims,
            token,
        })
    }
    fn check(&self, p: &mut LiveProcess) -> Result<()> {
        let base = p.base;
        if user_home(p, self.world)? != self.home
            || !crate::map_source_unchanged(p, base, self.dims)
        {
            return Err("当前世界或主仓库已变化，请重新读取居民".into());
        }
        Ok(())
    }
    fn table(&self, game: &LiveProcess) -> Result<Vec<u8>> {
        let begin = read_word(game, self.home + STATES)?;
        let end = read_word(game, self.home + STATES + 4)?;
        let cap = read_word(game, self.home + STATES + 8)?;
        if !valid_runtime_pointer(begin as i32)
            || end > cap
            || end <= begin
            || end - begin > 128 * (INFO_BYTES as u32)
        {
            return Err("主仓库状态列表未就绪".into());
        }
        arrival_state(
            &game
                .read_bytes(begin, (end - begin) as usize)
                .map_err(|e| e.to_string())?,
        )
    }
    fn ready(&self, p: &LiveProcess) -> Result<()> {
        warehouse_ready(p, self.home)?;
        let flags = p
            .read_bytes(self.home + 0x328, 12)
            .map_err(|e| e.to_string())?;
        if flags[0] != 1
            || flags[2] != 0
            || flags[8..11].iter().any(|x| *x != 0)
            || !state_matches(
                &p.read_bytes(self.home + STATE, 28)
                    .map_err(|e| e.to_string())?,
                IDLE,
                "idle",
            )
            || !valid_runtime_pointer(read_word(p, self.home + 0x110)? as i32)
        {
            return Err("请等待主仓库空闲后再生成普通居民".into());
        }
        if read_word(p, self.world.worker_manager + 0x18)? != 0
            || read_word(p, self.world.worker_manager + 0x1C)? != 0
        {
            return Err("当前有居民正在自然到达，请稍后再试".into());
        }
        Ok(())
    }
}

pub(super) fn options(process: &mut LiveProcess, options: &mut Value) -> Result<()> {
    let src = Source::open(process)?;
    src.table(process)?;
    let roster = src.world.workers(process)?;
    options["pid"] = json!(process.pid);
    options["world_session"] = json!(src.token);
    options["resident_count"] = json!(roster.len());
    crate::skill_slots::spawn_options(process, options);
    options["ready_note"] = json!(src.ready(process).err());
    Ok(())
}

// The three fields are changed in one suspended frame. The flag and
// pending action are never published before the inline class is valid.
struct Ticket {
    home: u32,
    old: Vec<u8>,
    empty: Vec<u8>,
    class: [u8; 24],
    state: Vec<u8>,
}
impl Ticket {
    fn prepare(
        memory: &impl MemorySource,
        home: u32,
        gender: Gender,
        state: Vec<u8>,
    ) -> Result<Self> {
        let old = memory
            .read(home + SPAWN_CLASS, 24)
            .map_err(|e| e.to_string())?;
        let empty = memory.read(home + PENDING, 28).map_err(|e| e.to_string())?;
        if inline_class(&old).is_none()
            || !state_matches(&empty, 0, "")
            || !state_matches(&state, ARRIVAL, "portaling")
            || memory.read(home + REQUEST, 1).ok().as_deref() != Some(&[0])
        {
            return Err("主仓库已有其他请求或居民类型不可读，未提交".into());
        }
        Ok(Self {
            home,
            old,
            empty,
            class: inline_class_bytes(gender.class())?,
            state,
        })
    }
    fn fields(&self) -> [(u32, &[u8], &[u8]); 3] {
        [
            (self.home + SPAWN_CLASS, &self.old, &self.class),
            (self.home + REQUEST, &[0], &[1]),
            (self.home + PENDING, &self.empty, &self.state),
        ]
    }
    fn rollback(&self, memory: &mut impl MemorySource, n: usize) -> bool {
        let mut restored = true;
        for &(addr, old, _) in self.fields()[..n].iter().rev() {
            if memory.read(addr, old.len()).ok().as_deref() == Some(old) {
                continue;
            }
            if memory.write(addr, old).is_err()
                || memory.read(addr, old.len()).ok().as_deref() != Some(old)
            {
                restored = false;
            }
        }
        restored
    }
    fn publish(&self, memory: &mut impl MemorySource) -> std::result::Result<(), bool> {
        for (i, (addr, _, new)) in self.fields().into_iter().enumerate() {
            if memory.write(addr, new).is_err()
                || memory.read(addr, new.len()).ok().as_deref() != Some(new)
            {
                return Err(self.rollback(memory, i + 1));
            }
        }
        Ok(())
    }
    fn cancel_unconsumed(&self, p: &mut LiveProcess, source: &Source) -> bool {
        let Ok(_pause) = p.suspend() else {
            return false;
        };
        if source.check(p).is_err()
            || !self
                .fields()
                .iter()
                .all(|(a, _, v)| p.read(*a, v.len()).ok().as_deref() == Some(*v))
        {
            return false;
        }
        self.rollback(p, 3)
    }
}

fn running(game: &mut LiveProcess) -> Result<()> {
    let clock = crate::locate_time_objects(game)
        .0
        .ok_or("没有读取到游戏时间")?;
    let base = game.base;
    let reader = Game::new(game, base);
    let first = reader
        .read_time_state(clock)
        .ok_or("等待游戏进入世界")?
        .current;
    let deadline = Instant::now() + Duration::from_millis(850);
    while Instant::now() < deadline {
        thread::sleep(Duration::from_millis(16));
        if reader
            .read_time_state(clock)
            .is_some_and(|t| t.current != first)
        {
            return Ok(());
        }
    }
    Err("请先让游戏继续运行，再生成居民".into())
}

pub(crate) fn worker_serial(game: &LiveProcess, worker: u32) -> Result<u32> {
    if read_word(game, worker)? != game.base + WORKER_TYPE {
        return Err("新增对象类型与居民不符".into());
    }
    let transform = read_word(game, worker + 0x74)?;
    if !valid_runtime_pointer(transform as i32) || read_word(game, transform + 4)? != worker + 0x4c
    {
        return Err("新居民尚未登记位置".into());
    }
    let serial = read_word(game, transform + 0x7c)?;
    if serial == 0 || serial == u32::MAX {
        return Err("新居民编号不可读".into());
    }
    Ok(serial)
}

pub(super) fn spawn(
    p: &mut LiveProcess,
    request: &SpawnRequest,
    expected: Option<(u32, &str)>,
) -> Result<Value> {
    let _lock = crate::NATIVE_QUEUE_LOCK
        .try_lock()
        .map_err(|_| "已有游戏操作正在执行，请稍后再试")?;
    let requested = crate::skill_slots::canonical(&request.skills)?;
    crate::skill_slots::preflight(p, &requested)?;
    let source = Source::open(p)?;
    if expected.is_some_and(|(pid, world)| pid != p.pid || world != source.token) {
        return Err("生成窗口属于其他存档，请重新打开".into());
    }
    source.ready(p)?;
    running(p)?;
    let world = source.world;
    let base = p.base;
    let (ticket, before) = {
        let _pause = p.suspend().map_err(|e| e.to_string())?;
        source.check(p)?;
        source.ready(p)?;
        let before = world.workers(p)?;
        if before.len() >= 256 {
            return Err("已达到可核对的居民数量上限".into());
        }
        let ticket = Ticket::prepare(p, source.home, request.gender, source.table(p)?)?;
        if let Err(restored) = ticket.publish(p) {
            return Ok(
                json!({"ok":false,"created":false,"queued":!restored,"confirmed":false,
                "rolled_back":restored,"retry_safe":restored,
                "error":if restored {"到达请求未提交，主仓库已恢复"} else {"无法确认主仓库已恢复，请先核对居民名单，勿重复点击"}}),
            );
        }
        (ticket, before)
    };
    let mut created = None;
    let mut cancelled = false;
    let result = (|| -> Result<Value> {
        let submitted = Instant::now();
        let limit = submitted + Duration::from_secs(12);
        let mut observed = None;
        let mut checked_pending = false;
        loop {
            thread::sleep(Duration::from_millis(32));
            source.check(p)?;
            let current = world.workers(p)?;
            validate_worker_count_delta(before.len(), current.len())?;
            if !before.is_subset(&current) {
                return Err("原有居民名单已变化，已停止设置姓名和技能".into());
            }
            if current.len() == before.len() + 1 && super::warehouse_pending(p, source.home)? == 0 {
                if let Some(worker) = new_worker(p, &before, &current, request.gender.class())? {
                    let serial = worker_serial(p, worker)?;
                    if observed == Some((worker, serial)) {
                        created = Some(worker);
                        break;
                    }
                    observed = Some((worker, serial));
                }
            }
            if !checked_pending && submitted.elapsed() > Duration::from_secs(2) {
                checked_pending = true;
                if ticket.cancel_unconsumed(p, &source) {
                    cancelled = true;
                    return Err("游戏未接收到达请求，已撤回".into());
                }
            }
            if Instant::now() >= limit {
                return Err(
                    "到达请求已提交，尚未确认新居民，请等待游戏运行并刷新名单，勿重复生成".into(),
                );
            }
        }
        let (worker, serial) = observed.ok_or("未确认新居民")?;
        let gender = match request.gender {
            Gender::Male => 0,
            Gender::Female => 1,
        };
        let layout = ctw_game::read_layout::ReadLayout::for_build(p.read_only_build());
        let (row, roster_key) = {
            let _pause = p.suspend().map_err(|e| e.to_string())?;
            source.check(p)?;
            validate_worker(p, world, worker, request.gender)?;
            if worker_serial(p, worker)? != serial
                || read_word(p, worker + layout.gender)? != gender
            {
                return Err("新增居民身份或性别不符，未设置姓名".into());
            }
            let addr = worker + ctw_game::dwarf_offsets::DWARF_NAME_INDEX;
            let previous = read_word(p, addr)?;
            let verify = |p: &mut LiveProcess| -> Result<ctw_game::Dwarf> {
                let roster = Game::new(p, base).read_dwarf_roster(None)?;
                let row = roster
                    .rows
                    .into_iter()
                    .find(|r| r.address == worker)
                    .ok_or("本局居民名单未找到新增对象")?;
                if row.gender != gender as i32
                    || row.name.is_empty()
                    || request
                        .name
                        .is_some_and(|i| row.name != request.gender.names()[i])
                {
                    return Err("新居民的姓名或性别尚未确认".into());
                }
                Ok(row)
            };
            let row = if let Some(index) = request.name {
                let change = super::write_word(p, addr, index as u32).and_then(|_| verify(p));
                if change.is_err()
                    && (super::write_word(p, addr, previous).is_err()
                        || read_word(p, addr) != Ok(previous))
                {
                    return Err("居民已生成，姓名恢复未确认".into());
                }
                change?
            } else {
                verify(p)?
            };
            let roster_key = if requested.is_empty() {
                Ok(String::new())
            } else {
                (|| -> Result<String> {
                    let workers = world.workers(p)?;
                    if workers.len() != before.len() + 1
                        || !before.is_subset(&workers)
                        || !workers.contains(&worker)
                    {
                        return Err("到达后的居民名单发生变化，未设置技能".into());
                    }
                    let image = p.image_path();
                    let roster = Game::new(p, base).read_dwarf_roster(image.as_deref())?;
                    if roster.skipped() != 0 {
                        return Err("到达后名单未就绪，未设置技能".into());
                    }
                    crate::vital_session::roster_key(&source.token, &roster.rows)
                        .ok_or_else(|| "到达后无法核对居民名单".into())
                })()
            };
            (row, roster_key)
        };
        // Reuse this request's queue guard. A native skill insertion needs
        // game updates, so the name verification pause must have ended.
        let assigned = roster_key.as_deref().map_err(Clone::clone).and_then(|key| {
            crate::skill_slots::arrival(p, worker, serial, &source.token, key, &requested, &_lock)
        });
        // Arrival already consumed the warehouse request. A later skill
        // failure must never offer to create this resident a second time.
        let (assigned, cleanup_warning) = match assigned {
            Ok(rows) => rows,
            Err(reason) => {
                return Ok(
                    json!({"ok":false,"created":true,"queued":true,"confirmed":true,
                "retry_safe":false,"request_state":"arrived_skills_failed","skills_applied":false,"reentry_available":false,
                "pid":p.pid,"world_session":source.token,"address":format!("0x{worker:X}"),
                "serial":serial,"name":row.name,"gender":row.gender,"before_count":before.len(),
                "after_count":before.len()+1,"error":format!("请在居民档案中核对「{}」的技能。{}，请勿重复生成",row.name,reason)}),
                )
            }
        };
        let skills = assigned
            .as_ref()
            .map(|s| crate::skill_slots::rows(&s.skills))
            .unwrap_or_default();
        let mut reply = json!({"ok":true,"created":true,"queued":true,"confirmed":true,"native_result":1,
            "skills_applied":!requested.is_empty(),"skills":skills,"cleanup_warning":cleanup_warning,
            "request_state":"completed","retry_safe":true,"gender_code":request.gender.code(),"serial":serial,
            "before_count":before.len(),"after_count":before.len()+1,"address":format!("0x{worker:X}"),
            "warehouse":format!("0x{:X}",source.home),"name":row.name,"gender":row.gender,
            "pid":p.pid,"world_session":source.token,"restored_all":true});
        let roster = roster_key.as_deref().ok().filter(|key| !key.is_empty());
        let target =
            super::reentry::target(p, worker, serial, &source.token, roster, assigned.as_ref());
        super::reentry::record(&mut reply, target, None);
        Ok(reply)
    })();
    match result {
        Ok(reply) => Ok(reply),
        Err(error) => {
            let (stage, retry) =
                super::request_metadata(true, !cancelled, cancelled, !cancelled, false);
            Ok(
                json!({"ok":false,"created":created.is_some(),"confirmed":false,"queued":!cancelled,
                "error":error,"request_state":stage,"retry_safe":retry,"before_count":before.len()}),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctw_memory::{MemError, MockMemory};
    const HOME: u32 = 0x100000;
    fn action(code: u32, name: &str) -> Vec<u8> {
        let mut state = code.to_le_bytes().to_vec();
        let mut text = [0u8; 24];
        text[20] = 15;
        if !name.is_empty() {
            text = inline_class_bytes(name).unwrap();
        }
        state.extend_from_slice(&text);
        state
    }
    fn memory() -> MockMemory {
        let mut mem = MockMemory::new();
        mem.map(HOME + PENDING, action(0, ""));
        mem.map(HOME + REQUEST, vec![0]);
        mem.map(
            HOME + SPAWN_CLASS,
            inline_class_bytes("worker").unwrap().to_vec(),
        );
        mem
    }
    #[test]
    fn only_a_unique_arrival_returning_to_idle_can_be_queued() {
        let state = action(ARRIVAL, "portaling");
        let table = [state.clone(), vec![0; 4], action(IDLE, "idle")].concat();
        assert_eq!(arrival_state(&table).unwrap(), state);
        assert!(arrival_state(&table[..59]).is_err());
        assert!(arrival_state(&[table.clone(), table].concat()).is_err());
        assert!(arrival_state(&[state, vec![0; 4], action(IDLE, "busy")].concat()).is_err());
    }
    #[test]
    fn previous_or_overlapping_request_is_not_replaced() {
        let mut mem = memory();
        let snapshot = mem.snapshot();
        let ticket =
            Ticket::prepare(&mem, HOME, Gender::Female, action(ARRIVAL, "portaling")).unwrap();
        ticket.publish(&mut mem).unwrap();
        assert_eq!(
            inline_class(&mem.read(HOME + SPAWN_CLASS, 24).unwrap()),
            Some("worker_female")
        );
        assert!(Ticket::prepare(&mem, HOME, Gender::Male, action(ARRIVAL, "portaling")).is_err());
        assert!(ticket.rollback(&mut mem, 3));
        assert_eq!(mem.snapshot(), snapshot);
        mem.write(HOME + REQUEST, &[1]).unwrap();
        assert!(Ticket::prepare(&mem, HOME, Gender::Male, action(ARRIVAL, "portaling")).is_err());
        mem.write(HOME + REQUEST, &[0]).unwrap();
        mem.write(HOME + SPAWN_CLASS + 20, &[40]).unwrap();
        assert!(Ticket::prepare(&mem, HOME, Gender::Male, action(ARRIVAL, "portaling")).is_err());
    }
    struct Fault(MockMemory, Option<u32>, bool);
    impl MemorySource for Fault {
        fn read(&self, a: u32, n: usize) -> ctw_memory::Result<Vec<u8>> {
            self.0.read(a, n)
        }
        fn write(&mut self, a: u32, data: &[u8]) -> ctw_memory::Result<()> {
            if self.1 == Some(a) {
                if !self.2 {
                    self.1 = None;
                }
                self.0.write(a, &data[..1])?;
                return Err(MemError::Io("interrupted".into()));
            }
            self.0.write(a, data)
        }
    }
    #[test]
    fn failure_at_each_field_restores_the_request_before_resuming() {
        for address in [SPAWN_CLASS, REQUEST, PENDING] {
            let mut mem = Fault(memory(), Some(HOME + address), false);
            let before = mem.0.snapshot();
            let ticket =
                Ticket::prepare(&mem, HOME, Gender::Female, action(ARRIVAL, "portaling")).unwrap();
            assert_eq!(ticket.publish(&mut mem), Err(true));
            assert_eq!(mem.0.snapshot(), before);
        }
        let mut mem = Fault(memory(), Some(HOME + REQUEST), true);
        let ticket =
            Ticket::prepare(&mem, HOME, Gender::Female, action(ARRIVAL, "portaling")).unwrap();
        assert_eq!(ticket.publish(&mut mem), Err(false));
    }
}
