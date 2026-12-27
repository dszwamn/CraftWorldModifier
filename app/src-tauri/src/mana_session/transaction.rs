//! A maximum and its current value are one logical change. Lower the
//! current value first when shrinking, raise the maximum first when growing.
use super::{Pair, Result};
use crate::world_session::World;
use ctw_memory::LiveProcess;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Field {
    Current,
    Maximum,
}

pub(super) trait Store {
    fn read(&mut self) -> Result<Pair>;
    fn put(&mut self, field: Field, value: f32) -> Result<()>;
}

pub(super) struct Live<'a> {
    pub owner: &'a World,
    pub process: &'a mut LiveProcess,
}

impl Store for Live<'_> {
    fn read(&mut self) -> Result<Pair> {
        self.owner.check(self.process)?;
        let (base, path) = (self.process.base, self.process.image_path());
        let (a, b) = ctw_game::Game::new(self.process, base)
            .read_mana_pair(path.as_deref())
            .ok_or("无法读取完整法力和上限")?;
        self.owner.check(self.process)?;
        Pair::new(a, b)
    }
    fn put(&mut self, field: Field, value: f32) -> Result<()> {
        self.owner.check(self.process)?;
        let (base, path) = (self.process.base, self.process.image_path());
        let mut game = ctw_game::Game::new(self.process, base);
        match field {
            Field::Current => game.write_mana(value, path.as_deref()),
            Field::Maximum => game.write_mana_max(value, path.as_deref()),
        }
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Failure {
    Stale,
    Restored,
    Unknown,
}
impl Failure {
    pub fn message(&self) -> &'static str {
        match self {
            Self::Stale => "法力或上限已变化，请重新读取",
            Self::Restored => "未完成调整，已核实法力和上限均为原值",
            Self::Unknown => "法力或上限的结果未确认，已停止操作，请刷新核对",
        }
    }
}

fn next(old: Pair, target: Pair) -> (Field, f32, Pair) {
    if old.maximum != target.maximum && old.current <= target.maximum {
        (
            Field::Maximum,
            target.maximum,
            Pair {
                maximum: target.maximum,
                ..old
            },
        )
    } else {
        (
            Field::Current,
            target.current,
            Pair {
                current: target.current,
                ..old
            },
        )
    }
}

// Restore only our own most recent, confirmed intermediate state. A read
// failure, new world or external value is never followed by a blind write.
fn rollback(s: &mut impl Store, mut actual: Pair, before: Pair) -> Failure {
    while actual != before {
        if s.read() != Ok(actual) {
            return Failure::Unknown;
        }
        let (field, value, expected) = next(actual, before);
        let _ = s.put(field, value);
        if s.read() != Ok(expected) {
            return Failure::Unknown;
        }
        actual = expected;
    }
    Failure::Restored
}

pub(super) fn apply(
    s: &mut impl Store,
    before: Pair,
    target: Pair,
) -> std::result::Result<(), Failure> {
    let mut now = before;
    while now != target {
        if s.read() != Ok(now) {
            return Err(if now == before {
                Failure::Stale
            } else {
                Failure::Unknown
            });
        }
        let (field, value, expected) = next(now, target);
        let wrote = s.put(field, value).is_ok();
        match s.read() {
            Ok(v) if v == expected && wrote => now = v,
            Ok(v) if v == expected || v == now => return Err(rollback(s, v, before)),
            _ => return Err(Failure::Unknown),
        }
    }
    Ok(())
}
