//! Gold edits, undo and both kinds of live rules share a world and a lock.
//! The token describes this loaded world only. It does not identify a save on disk.
use super::{clean_gold_rule, gold_target, GoldRule};
use crate::world_session::source;
use ctw_memory::LiveProcess;
use serde_json::{json, Value};
use std::sync::Mutex;

#[cfg(test)]
mod tests;

type Result<T> = std::result::Result<T, String>;

#[derive(Clone)]
struct Running {
    rule: GoldRule,
    generation: u64,
    quick: bool,
}
#[derive(Default)]
struct Wallet {
    world: Option<String>,
    // An operation can be restored only while the last observed balance
    // still equals the result of that very operation.
    previous: Option<(u32, u32)>,
    running: Option<Running>,
    generation: u64,
}
static WALLET: Mutex<Wallet> = Mutex::new(Wallet {
    world: None,
    previous: None,
    running: None,
    generation: 0,
});

impl Wallet {
    fn observe(&mut self, world: Option<&str>, current: Option<u32>) {
        if self.world.as_deref() != world || world.is_none() || current.is_none() {
            self.previous = None;
            self.running = None;
            self.world = world.map(str::to_owned);
        }
        if self
            .previous
            .is_some_and(|(_, after)| Some(after) != current)
        {
            self.previous = None;
        }
    }

    fn request(
        &mut self,
        world: &str,
        current: u32,
        op: &str,
        value: Option<f64>,
        expected: Option<u32>,
    ) -> Result<u32> {
        self.observe(Some(world), Some(current));
        if self.running.is_some() {
            return Err("请先停用金币规则或固定锁定".into());
        }
        if expected.is_some_and(|n| n != current) {
            return Err("余额已变化，请刷新后重新确认".into());
        }
        match op {
            "restore" => self
                .previous
                .map(|(before, _)| before)
                .filter(|&before| value == Some(f64::from(before)))
                .ok_or_else(|| "本局没有匹配当前余额的恢复记录".into()),
            "set" | "multiply" | "percent" if value.is_some_and(|n| n < 0.) => {
                Err("金币目标或倍率不能为负数".into())
            }
            "set" | "add" | "multiply" | "percent" => {
                crate::save_project::basics::gold_target(i64::from(current), op, value)
                    .and_then(|n| u32::try_from(n).map_err(|_| "金币目标无效".into()))
            }
            _ => Err("未知的金币操作".into()),
        }
    }

    fn record(&mut self, before: u32, target: u32, remember: bool) {
        if before != target {
            self.previous = remember.then_some((before, target));
        }
    }
    fn start(&mut self, rule: GoldRule, quick: bool) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.previous = None;
        self.running = Some(Running {
            rule,
            generation: self.generation,
            quick,
        });
        self.generation
    }
    fn active(&self, generation: u64) -> Option<&Running> {
        self.running.as_ref().filter(|r| r.generation == generation)
    }
    fn stop(&mut self, world: &str, quick: bool) -> Result<()> {
        if self.running.is_some()
            && (self.world.as_deref() != Some(world)
                || self.running.as_ref().is_some_and(|r| r.quick != quick))
        {
            return Err("当前规则已变化，请重新读取".into());
        }
        self.running = None;
        Ok(())
    }
}

// Read the balance and wallet state together. A slow read must not invalidate
// a newer edit or stop a rule started in another world.
pub(super) fn snapshot<T>(
    read: impl FnOnce() -> T,
    values: impl FnOnce(&T) -> (Option<&str>, Option<u32>),
) -> (T, Option<GoldRule>, Option<u32>) {
    let state = WALLET.lock();
    let reading = read();
    let Ok(mut w) = state else {
        return (reading, None, None);
    };
    let (world, balance) = values(&reading);
    w.observe(world, balance);
    (
        reading,
        w.running
            .as_ref()
            .filter(|r| !r.quick)
            .map(|r| r.rule.clone()),
        w.previous.map(|(n, _)| n),
    )
}

// Inventory already holds ItemLocks. Never wait for WALLET in the reverse
// lock order. While the wallet is busy the caller can retry after a refresh.
pub(super) fn inventory_check() -> Result<()> {
    let w = WALLET.try_lock().map_err(|_| "金币正在核对，请稍后重试")?;
    if w.running.is_some() {
        return Err("请先停用金币规则或固定锁定".into());
    }
    Ok(())
}
pub(super) fn quick_target(world: Option<&crate::world_session::World>) -> Option<i64> {
    let wallet = WALLET.lock().ok()?;
    if wallet.world.as_deref() != Some(world?.token.as_str()) {
        return None;
    }
    wallet.running.as_ref().filter(|r| r.quick)?.rule.fixed
}

fn balance(p: &mut LiveProcess, pid: u32, world: &str) -> Result<u32> {
    if p.pid != pid
        || !ctw_memory::supports_steam_write(p.read_only_build())
        || source(p).as_deref() != Some(world)
    {
        return Err("当前构建只读或已切换世界，请重新读取".into());
    }
    let (base, path) = (p.base, p.image_path());
    let mut game = ctw_game::Game::new(p, base);
    let wallet = game.read_gold(path.as_deref()).ok_or("金币读取失败")?;
    if wallet > super::GOLD_ECONOMY_MAX as u32
        || game.read_money() != Some(wallet)
        || source(p).as_deref() != Some(world)
    {
        return Err("本局余额与库存金币未能同时确认".into());
    }
    Ok(wallet)
}
fn commit(p: &mut LiveProcess, world: &str, before: u32, target: u32) -> Result<()> {
    if before == target {
        return Ok(());
    }
    if source(p).as_deref() != Some(world) {
        return Err("提交前已切换世界".into());
    }
    let base = p.base;
    ctw_game::Game::new(p, base).write_gold_checked(before, target)?;
    if balance(p, p.pid, world)? != target {
        return Err("操作后的库存与余额未能确认，请重新读取".into());
    }
    Ok(())
}

fn unlocked(pid: u32) -> Result<std::sync::MutexGuard<'static, crate::ItemLocks>> {
    let locks = crate::checked_locks(pid)?;
    if locks.targets.contains_key("money") {
        return Err("请先解除库存中 money 的数量锁定".into());
    }
    Ok(locks)
}

fn history_value(world: &str, pid: u32, expected: u32, value: u32) -> Value {
    json!({"kind":"gold","world":world,"pid":pid,"expected":expected,"value":value})
}

pub(super) fn edit(
    pid: u32,
    world: &str,
    op: &str,
    value: Option<f64>,
    expected: Option<u32>,
    record: bool,
) -> Result<Value> {
    if world.len() != 64 || pid == 0 {
        return Err("缺少本局标识，请重新读取".into());
    }
    let mut p = crate::reviewed_process(pid)?;
    let mut w = WALLET.lock().map_err(|_| "金币状态不可用")?;
    let locks = unlocked(pid)?;
    let before = balance(&mut p, pid, world)?;
    let target = w.request(world, before, op, value, expected)?;
    if target != before {
        commit(&mut p, world, before, target)?;
        w.record(before, target, record && op != "restore");
        drop(locks);
        drop(w);
        if record {
            let title = match op {
                "add" => "增减金币",
                "multiply" => "金币倍率",
                "percent" => "金币百分比",
                "restore" => "恢复金币",
                _ => "设置金币",
            };
            crate::push_history_verifiable(
                "gold",
                title.into(),
                before.to_string(),
                target.to_string(),
                Some(history_value(world, pid, target, before)),
                Some(history_value(world, pid, before, target)),
                json!({"kind":"gold","value":target,"source_pid":pid,"source_base":p.base,
                    "world_session":world}),
            );
        }
    }
    Ok(
        json!({"ok":true,"pid":pid,"world_session":world,"changed":target!=before,"before":before,"after":target,
              "value":target,"delta":i64::from(target)-i64::from(before)}),
    )
}

pub(super) fn replay(payload: &Value) -> Result<()> {
    let field = |k: &str| {
        payload[k]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("金币历史记录不完整")
    };
    let world = payload["world"]
        .as_str()
        .ok_or("缺少本局来源，不能重放这条记录")?;
    let value = field("value")?;
    if value > super::GOLD_ECONOMY_MAX as u32 {
        return Err("金币历史值超出范围".into());
    }
    edit(
        field("pid")?,
        world,
        "set",
        Some(value.into()),
        Some(field("expected")?),
        false,
    )?;
    Ok(())
}

fn tick(w: &mut Wallet, generation: u64, run: impl FnOnce(&GoldRule) -> Result<()>) -> bool {
    let Some(active) = w.active(generation) else {
        return false;
    };
    if run(&active.rule).is_err() {
        w.running = None;
        return false;
    }
    true
}
fn schedule(mut p: LiveProcess, world: String, generation: u64) {
    let pid = p.pid;
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(500));
        let Ok(mut w) = WALLET.lock() else { return };
        let keep = tick(&mut w, generation, |rule| {
            let _locks = unlocked(pid)?;
            let current = balance(&mut p, pid, &world)?;
            if let Some(target) = gold_target(rule, current) {
                commit(&mut p, &world, current, target)?;
            }
            Ok(())
        });
        if !keep {
            return;
        }
    });
}

pub(super) fn set_rule(
    pid: u32,
    world: String,
    requested: Option<GoldRule>,
    quick: bool,
    enabled: bool,
) -> Result<Value> {
    if world.len() != 64 || pid == 0 {
        return Err("缺少本局标识，请重新读取".into());
    }
    let mut w = WALLET.lock().map_err(|_| "金币规则不可用")?;
    if !enabled {
        w.stop(&world, quick)?;
        return Ok(
            json!({"ok":true,"kind":"gold","enabled":false,"pid":pid,"world_session":world}),
        );
    }
    let mut p = crate::reviewed_process(pid)?;
    let _locks = unlocked(pid)?;
    let current = balance(&mut p, pid, &world)?;
    w.observe(Some(&world), Some(current));
    if w.running
        .as_ref()
        .is_some_and(|r| quick || r.quick != quick)
    {
        return Err("请先关闭另一条金币规则".into());
    }
    let rule = if quick {
        clean_gold_rule("fixed", None, None, Some(current.into()))?
    } else {
        requested.ok_or("缺少金币规则")?
    };
    if let Some(target) = gold_target(&rule, current) {
        if let Err(error) = commit(&mut p, &world, current, target) {
            w.running = None;
            return Err(error);
        }
    }
    let generation = w.start(rule.clone(), quick);
    let result = json!({"ok":true,"pid":pid,"world_session":world,"kind":"gold","enabled":true,"rule":rule,"value":current});
    schedule(p, world, generation);
    Ok(result)
}
