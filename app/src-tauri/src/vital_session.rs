//! F012 / F019. Resolve an index only inside the exact roster reviewed by
//! the page. A local alias, a moving coordinate and hunger are not identity.
use crate::{
    dwarf_review::{self, Field, Sample},
    world_session::World,
};
use ctw_game::{Dwarf, Game};
use ctw_memory::LiveProcess;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::Mutex;

mod locks;

type Result<T> = std::result::Result<T, String>;
type Limits = (f32, f32);
static SERIAL: Mutex<()> = Mutex::new(());

pub(super) fn roster_key(world: &str, rows: &[Dwarf]) -> Option<String> {
    if rows.is_empty() || rows.len() > ctw_game::dwarf_offsets::MAX_DWARVES as usize {
        return None;
    }
    let mut addresses = std::collections::BTreeSet::new();
    let mut ids = Vec::with_capacity(rows.len());
    for (i, d) in rows.iter().enumerate() {
        if d.index != i as i32
            || !ctw_game::valid_runtime_pointer(d.address as i32)
            || !addresses.insert(d.address)
            || d.name.trim().is_empty()
            || d.gender < 0
        {
            return None;
        }
        ids.push((
            d.index,
            d.address,
            &d.name,
            d.hero.map(|v|(v.id,v.serial)),
            d.max_satiety.to_bits(),
            d.gender,
            d.max_hp.map(f32::to_bits),
        ));
    }
    let bytes = serde_json::to_vec(&(world, ids)).ok()?;
    Some(crate::save_snapshots::digest(&bytes))
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Fields {
    x: Option<f32>,
    y: Option<f32>,
    hp: Option<f32>,
    sat: Option<f32>,
}

impl Fields {
    pub(super) fn from_options(
        x: Option<f32>,
        y: Option<f32>,
        hp: Option<f32>,
        sat: Option<f32>,
    ) -> Self {
        Self { x, y, hp, sat }
    }
    fn values(self) -> [(Field, Option<f32>); 4] {
        [
            (Field::X, self.x),
            (Field::Y, self.y),
            (Field::Health, self.hp),
            (Field::Satiety, self.sat),
        ]
    }
    fn project(self, d: &Dwarf) -> Self {
        Self {
            x: self.x.map(|_| d.x),
            y: self.y.map(|_| d.y),
            hp: self.hp.and(d.hp),
            sat: self.sat.and(d.satiety),
        }
    }
    fn assign(self, d: &mut Dwarf) {
        if let Some(n) = self.x {
            d.x = n;
        }
        if let Some(n) = self.y {
            d.y = n;
        }
        if self.hp.is_some() {
            d.hp = self.hp;
        }
        if self.sat.is_some() {
            d.satiety = self.sat;
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Change {
    index: i32,
    before: Fields,
    after: Fields,
}
impl Change {
    fn reversed(&self) -> Self {
        Self {
            index: self.index,
            before: self.after,
            after: self.before,
        }
    }
}

fn edit(d: &Dwarf, mut fields: Fields, limits: Limits) -> Result<Option<Change>> {
    if fields == Fields::default() {
        return Err("请至少选择一项属性".into());
    }
    let finite = |v: f32, limit: f32| v.is_finite() && (0. ..=limit).contains(&v);
    for (axis, requested, old, bound) in [
        ("X", &mut fields.x, d.x, limits.0),
        ("Y", &mut fields.y, d.y, limits.1),
    ] {
        if let Some(n) = *requested {
            if ![n, old].into_iter().all(|v| finite(v, 20000.) && v < bound) {
                return Err(format!("{axis} 坐标不在当前地图可恢复的范围内"));
            }
            if n == old {
                *requested = None;
            }
        }
    }
    if let Some(n) = fields.hp {
        let max = d
            .max_hp
            .filter(|v| finite(*v, 100000.) && *v > 0.)
            .ok_or("生命上限不可用")?;
        let old = d.hp.filter(|v| finite(*v, max)).ok_or("生命读数无效")?;
        if !finite(n, max) {
            return Err(format!("生命需在 0 至 {max} 之间"));
        }
        if old == n {
            fields.hp = None;
        }
    }
    if let Some(n) = fields.sat {
        let old = d
            .satiety
            .filter(|v| finite(*v, d.max_satiety))
            .ok_or("饱食度不可用")?;
        if !finite(n, d.max_satiety) {
            return Err(format!("饱食度需在 0 至 {} 之间",d.max_satiety));
        }
        if old == n {
            fields.sat = None;
        }
    }
    Ok((fields != Fields::default()).then(|| Change {
        index: d.index,
        before: fields.project(d),
        after: fields,
    }))
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq)]
pub(super) enum Fill {
    #[serde(rename = "hp")]
    Health,
    #[serde(rename = "sat")]
    Satiety,
}
impl Fill {
    fn goal(self, d: &Dwarf) -> Option<Fields> {
        match self {
            Self::Health => {
                let max = d.max_hp.filter(|v| *v > 0. && *v <= 100000.)?;
                d.hp.filter(|v| v.is_finite() && *v >= 0. && *v <= max)?;
                Some(Fields {
                    hp: Some(max),
                    ..Fields::default()
                })
            }
            Self::Satiety => {
                d.satiety.filter(|v| (0. ..=d.max_satiety).contains(v))?;
                Some(Fields {
                    sat: Some(d.max_satiety),
                    ..Fields::default()
                })
            }
        }
    }
    fn label(self) -> &'static str {
        match self {
            Self::Health => "全体回血",
            Self::Satiety => "全体喂饱",
        }
    }
}

enum Request {
    One(i32, Fields),
    All(Fill),
    Replay(Vec<Change>),
}

#[derive(Default, Debug)]
struct Plan {
    changes: Vec<Change>,
    skipped: Vec<i32>,
    total: usize,
}
impl Plan {
    fn build(rows: &[Dwarf], limits: Limits, req: &Request) -> Result<Self> {
        let mut plan = Self::default();
        let find = |i: i32| {
            rows.get(i as usize)
                .filter(|d| d.index == i)
                .ok_or("人物不在当前名单内")
        };
        match req {
            Request::One(i, fields) => {
                plan.total = 1;
                if let Some(change) = edit(find(*i)?, *fields, limits)? {
                    plan.changes.push(change);
                }
            }
            Request::All(mode) => {
                plan.total = rows.len();
                for d in rows {
                    let Some(target) = mode.goal(d) else {
                        plan.skipped.push(d.index);
                        continue;
                    };
                    if let Some(change) = edit(d, target, limits)? {
                        plan.changes.push(change);
                    }
                }
            }
            Request::Replay(changes) => {
                if changes.is_empty() || changes.len() > rows.len() {
                    return Err("历史记录数量无效".into());
                }
                let mut seen = std::collections::BTreeSet::new();
                for c in changes {
                    let d = find(c.index)?;
                    if !seen.insert(c.index) || edit(d, c.after, limits)? != Some(*c) {
                        return Err("目标属性已变化或记录重复，未执行撤销或重做".into());
                    }
                }
                plan.changes = changes.clone();
                plan.total = changes.len();
            }
        }
        Ok(plan)
    }
}

trait Access {
    fn check(&mut self) -> Result<()>;
    fn read(&mut self) -> Result<Vec<Dwarf>>;
    fn write(&mut self, d: &Dwarf, fields: Fields) -> Result<()>;
    fn write_batch(&mut self, rows: &[(Dwarf, Fields)]) -> Result<()> {
        for (dwarf, fields) in rows {
            self.write(dwarf, *fields)?;
        }
        Ok(())
    }
}

struct Session<'a> {
    owner: &'a World,
    process: &'a mut LiveProcess,
    image: Option<String>,
}
impl Session<'_> {
    fn roster(&mut self) -> Result<Vec<Dwarf>> {
        let base = self.process.base;
        Game::new(self.process, base).read_dwarves(self.image.as_deref())
    }
}
impl Access for Session<'_> {
    fn check(&mut self) -> Result<()> {
        self.owner.check_vital(self.process)
    }
    fn read(&mut self) -> Result<Vec<Dwarf>> {
        self.check()?;
        let rows = self.roster()?;
        self.check()?;
        Ok(rows)
    }
    fn write(&mut self, d: &Dwarf, v: Fields) -> Result<()> {
        self.check()?;
        let base = self.process.base;
        Game::new(self.process, base).write_dwarf_fields(d.address, v.x, v.y, v.hp, v.sat)?;
        Ok(())
    }
    fn write_batch(&mut self, rows: &[(Dwarf, Fields)]) -> Result<()> {
        self.check()?;
        let batch = rows
            .iter()
            .map(|(dwarf, fields)| (dwarf.address, fields.x, fields.y, fields.hp, fields.sat))
            .collect::<Vec<_>>();
        Game::new(self.process, self.process.base).write_dwarf_fields_batch(&batch)?;
        self.check()
    }
}

// The game remains on one frame from the initial roster through verification.
// Recheck identity before touching any old addresses, including on failure.
fn commit(io: &mut impl Access, world: &str, key: &str, rows: &[Dwarf], plan: &Plan) -> Result<()> {
    if roster_key(world, rows).as_deref() != Some(key) {
        return Err("人物名单与操作不符".into());
    }
    io.check()?;
    if plan.changes.is_empty() {
        return Ok(());
    }
    let mut expected = rows.to_vec();
    let result = (|| {
        let batch = plan
            .changes
            .iter()
            .map(|change| (rows[change.index as usize].clone(), change.after))
            .collect::<Vec<_>>();
        io.write_batch(&batch)?;
        for change in &plan.changes {
            change.after.assign(&mut expected[change.index as usize]);
        }
        if io.read()? != expected {
            return Err("人物属性读回不符".to_string());
        }
        Ok(())
    })();
    let Err(error) = result else { return Ok(()) };
    let unconfirmed = || format!("{error}，无法确认已恢复，请检查本局人物属性");
    io.check().map_err(|_| unconfirmed())?;
    let actual = io.read().map_err(|_| unconfirmed())?;
    if actual == rows {
        return Err(format!("{error}，已确认原值未变"));
    }
    if roster_key(world, &actual).as_deref() != Some(key) {
        return Err(unconfirmed());
    }
    for c in plan.changes.iter().rev() {
        let i = c.index as usize;
        if c.before.project(&actual[i]) == c.before {
            continue;
        }
        if io.check().is_err() {
            return Err(unconfirmed());
        }
        // A failed write can still have taken effect. The final read decides.
        let _ = io.write(&rows[i], c.before);
    }
    if io.read().is_ok_and(|now| now == rows) {
        Err(format!("{error}，已复核全部原值"))
    } else {
        Err(unconfirmed())
    }
}
fn record(
    process: &mut LiveProcess,
    owner: &World,
    key: &str,
    rows: &[Dwarf],
    plan: &Plan,
    req: &Request,
) {
    if plan.changes.is_empty() || matches!(req, Request::Replay(_)) {
        return;
    }
    let mut samples = Vec::new();
    for change in &plan.changes {
        let d = &rows[change.index as usize];
        samples.extend(
            change
                .after
                .values()
                .into_iter()
                .filter_map(|(field, v)| v.map(|v| Sample::stat(d, field, v))),
        );
    }
    let (kind, title, before, after) = match req {
        Request::Replay(_) => return,
        Request::One(i, _) => {
            let describe = |undo| {
                samples
                    .iter()
                    .map(|s| s.text(undo))
                    .collect::<Vec<_>>()
                    .join(" / ")
            };
            (
                "dwarf",
                format!("{} 属性", rows[*i as usize].name),
                describe(true),
                describe(false),
            )
        }
        Request::All(mode) => (
            "heal",
            mode.label().to_owned(),
            format!("共 {} 位", plan.total),
            format!("已恢复 {} 位", plan.changes.len()),
        ),
    };
    let payload = |changes: &[Change]| json!({"kind":kind,"pid":owner.pid,"world_session":owner.token,"roster_key":key,"changes":changes});
    let reverse: Vec<_> = plan.changes.iter().map(Change::reversed).collect();
    // 全体恢复只需要当前批次的写入与读回确认。它曾经额外生成地图、存档
    // 指纹和居民名单复核目标，正是全体操作启动较慢的主要来源。单条属性
    // 编辑继续保留这份历史复核目标，批量恢复沿用当前会话内的撤销记录。
    let target = matches!(req, Request::One(..))
        .then(|| dwarf_review::verified_target(process, Some((owner, key)), &samples))
        .flatten();
    crate::push_history_verifiable(
        kind,
        title,
        before,
        after,
        Some(payload(&reverse)),
        Some(payload(&plan.changes)),
        target.unwrap_or_default(),
    );
}

fn open_vital(owner: &World) -> Result<LiveProcess> {
    let mut p =
        ctw_memory::LiveProcess::attach(crate::GAME_EXE).map_err(|error| error.to_string())?;
    if p.pid != owner.pid {
        return Err("游戏进程已切换，请重新读取".into());
    }
    if p.read_only_build() == Some(ctw_memory::STEAM_27594712) {
        p.allow_write_for_build(ctw_memory::STEAM_27594712)
            .map_err(|error| error.to_string())?;
    } else if !ctw_memory::supports_steam_write(p.read_only_build()) {
        return Err("当前版本矮人属性写入通道未确认".into());
    }
    owner.check_vital(&mut p)?;
    Ok(p)
}

fn run(owner: World, key: &str, req: Request) -> Result<Value> {
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("缺少本局名单标识".into());
    }
    let _guard = SERIAL.lock().map_err(|_| "人物操作繁忙")?;
    let mut p = open_vital(&owner)?;
    let image = p.image_path();
    let base = p.base;
    let (rows, plan) = {
        let _frame = p
            .suspend()
            .map_err(|e| format!("未能核对同一帧，未提交 · {e}"))?;
        let dims = crate::map_dimensions(&mut p, base)?;
        let mut io = Session {
            owner: &owner,
            process: &mut p,
            image,
        };
        let rows = io.read()?;
        if roster_key(&owner.token, &rows).as_deref() != Some(key) {
            return Err("人物名单、身份或生命上限已变化，请刷新后重试".into());
        }
        let plan = Plan::build(&rows, (dims.4, dims.5), &req)?;
        commit(&mut io, &owner.token, key, &rows, &plan)?;
        (rows, plan)
    };
    record(&mut p, &owner, key, &rows, &plan, &req);
    let confirmed = match &req {
        Request::One(i, fields) => {
            // Include unchanged requested fields as well. commit verified the
            // whole row or the initial read already matched every target.
            let mut row = rows[*i as usize].clone();
            if let Some(c) = plan.changes.first() {
                c.after.assign(&mut row);
            }
            json!({"index":i, "fields":fields.project(&row)})
        }
        Request::All(mode) => json!({"mode":mode}),
        Request::Replay(_) => Value::Null,
    };
    Ok(
        json!({"ok":true,"pid":owner.pid,"world_session":owner.token,"roster_key":key,
        "readback_ok":true,"confirmed":confirmed,"count":plan.changes.len(),"total":plan.total,
        "unchanged":plan.total-plan.changes.len()-plan.skipped.len(),
        "skipped":plan.skipped,"changes":plan.changes}),
    )
}

pub(super) fn one(
    pid: u32,
    token: String,
    key: String,
    index: i32,
    fields: Fields,
) -> Result<Value> {
    run(World::new(pid, token)?, &key, Request::One(index, fields))
}
pub(super) fn all(pid: u32, token: String, key: String, mode: Fill) -> Result<Value> {
    run(World::new(pid, token)?, &key, Request::All(mode))
}

pub(super) fn replay(payload: &Value) -> Result<()> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct History {
        kind: String,
        pid: u32,
        world_session: String,
        roster_key: String,
        changes: Vec<Change>,
    }
    let h: History =
        serde_json::from_value(payload.clone()).map_err(|_| "旧记录无法核对人物和原值，未执行")?;
    if !matches!(h.kind.as_str(), "dwarf" | "heal")
        || h.changes.is_empty()
        || (h.kind == "dwarf" && h.changes.len() != 1)
        || (h.kind == "heal"
            && h.changes.iter().any(|c| {
                c.after.x.is_some()
                    || c.after.y.is_some()
                    || c.after.hp.is_some() == c.after.sat.is_some()
                    || c.after.hp.is_some() != h.changes[0].after.hp.is_some()
            }))
    {
        return Err("历史记录中的属性范围无效".into());
    }
    run(
        World::new(h.pid, h.world_session)?,
        &h.roster_key,
        Request::Replay(h.changes),
    )
    .map(|_| ())
}

#[tauri::command(rename_all = "snake_case")]
pub(super) async fn get_vital_locks() -> Value {
    locks::get()
        .await
        .unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[tauri::command(rename_all = "snake_case")]
pub(super) async fn set_vital_lock(
    kind: String,
    enabled: bool,
    expected_pid: u32,
    expected_world_session: String,
) -> Value {
    locks::set(&kind, enabled, expected_pid, expected_world_session)
        .await
        .unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[cfg(test)]
mod tests;
