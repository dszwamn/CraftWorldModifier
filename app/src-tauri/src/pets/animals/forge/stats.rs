use super::*;

// Standalone forge 0.1.0's verified rendering coefficient on standard actors.
pub(super) const SCALE: u32 = 0x2e8;
pub(super) const HP: u32 = pets::PET_HEALTH_OFFSET;
pub(super) const MAX: u32 = pets::PET_MAX_HEALTH_OFFSET;
#[derive(Clone, Copy, Debug, serde::Serialize, PartialEq)]
pub(super) struct Stats {
    pub scale: f32,
    pub hp: f32,
    pub max_hp: f32,
}
pub(super) fn read(m: &impl MemorySource, obj: u32) -> Option<Stats> {
    let scale = pets::read_f32(m, obj.checked_add(SCALE)?)?;
    let hp = pets::read_secure_pair(m, obj.checked_add(HP)?, 0., 1e7)?;
    let max_hp = pets::read_secure_pair(m, obj.checked_add(MAX)?, 0.001, 1e7)?;
    (hp > 0. && hp <= max_hp + 0.001 && (0.01..=30.0).contains(&scale)).then_some(Stats {
        hp,
        max_hp,
        scale,
    })
}

// Preserve the original command's absolute scale. The optional relative
// mode uses a snapshot once, never the result from the previous tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Changes {
    pub scale: Option<f32>,
    #[serde(default)]
    pub relative: bool,
    pub hp: Option<f32>,
    pub max_hp: Option<f32>,
    #[serde(default)]
    pub fill: bool,
    pub seconds: u32,
}

pub(super) const MIN_SIZE: f32 = 0.05;
pub(super) const MAX_SIZE: f32 = 20.;
pub(super) const LIMIT_HP: f32 = 1_000_000.;
pub(super) const DURATION: u32 = 86400;

impl Changes {
    pub(super) fn check(self) -> Result<()> {
        if self.scale.is_none() && self.hp.is_none() && self.max_hp.is_none() && !self.fill {
            return Err("请至少选择一项要改造的属性。".into());
        }
        if self.relative && self.scale.is_none() || self.fill && self.hp.is_some() {
            return Err("体型或生命设置有冲突，请重新选择。".into());
        }
        if self
            .scale
            .is_some_and(|n| !(MIN_SIZE..=MAX_SIZE).contains(&n))
        {
            return Err("体型倍率须在 0.05 到 20 之间。".into());
        }
        if [self.hp, self.max_hp]
            .into_iter()
            .flatten()
            .any(|n| !(0.1..=LIMIT_HP).contains(&n))
        {
            return Err("生命值和生命上限须在 0.1 到 1,000,000 之间。".into());
        }
        if self.seconds > DURATION {
            return Err("定时时长最多 24 小时，或选择手动停止。".into());
        }
        Ok(())
    }
    pub(super) fn target(self, from: Stats) -> Result<Stats> {
        self.check()?;
        let scale = self.scale.map_or(
            from.scale,
            |s| if self.relative { s * from.scale } else { s },
        );
        if self.scale.is_some() && !(MIN_SIZE..=MAX_SIZE).contains(&scale) {
            return Err("按原体型计算的结果超出 0.05 到 20 倍，请改用指定倍率。".into());
        }
        let max_hp = self.max_hp.unwrap_or(from.max_hp);
        let hp = if self.fill {
            max_hp
        } else {
            self.hp.unwrap_or(from.hp)
        };
        if hp > max_hp && (self.hp.is_some() || self.max_hp.is_some() || self.fill) {
            return Err("当前生命会高于上限，请一起设置生命或勾选补满。".into());
        }
        Ok(Stats { scale, hp, max_hp })
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Effect {
    pub original: Stats,
    pub target: Stats,
    pub spec: Changes,
}
impl Effect {
    pub(super) fn new(original: Stats, spec: Changes) -> Result<Self> {
        Ok(Self {
            original,
            target: spec.target(original)?,
            spec,
        })
    }
    pub(super) fn next(self, now: Stats, restore: bool) -> Result<Stats> {
        let s = self.spec;
        let end = if restore { self.original } else { self.target };
        let max_hp = if s.max_hp.is_some() {
            end.max_hp
        } else {
            now.max_hp
        };
        let scale = if s.scale.is_some() {
            end.scale
        } else {
            now.scale
        };
        let hp = if s.fill && !restore {
            max_hp
        } else if s.hp.is_some() || s.fill {
            end.hp
        } else {
            now.hp
        };
        // Game-native HP can differ by a last-place bit from its maximum.
        // A scale-only task must never clamp that value or include it in its journal.
        if s.hp.is_none() && s.max_hp.is_none() && !s.fill {
            return Ok(Stats { scale, ..now });
        }
        if hp > max_hp && !(restore && s.max_hp.is_some() && s.hp.is_none() && !s.fill) {
            return Err("生命和上限已发生冲突，请刷新核对。".into());
        }
        // Only an upper limit was requested and natural healing took the
        // subject above the old ceiling. Keep all HP up to that ceiling.
        Ok(Stats {
            hp: hp.min(max_hp),
            max_hp,
            scale,
        })
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Edit {
    pub obj: u32,
    pub life_only: bool,
    pub before: Stats,
    pub after: Stats,
}

impl Edit {
    fn read(&self, m: &impl MemorySource) -> Option<Stats> {
        if self.life_only {
            life::read(m, self.obj)
        } else {
            read(m, self.obj)
        }
    }
}
#[derive(Debug)]
struct Field {
    ptr: u32,
    value: f32,
    original: Vec<u8>,
}

impl Field {
    fn apply(&self, m: &mut impl MemorySource) -> Result<()> {
        if self.original.len() == 4 {
            m.write(self.ptr, &self.value.to_le_bytes())
                .map_err(|_| "属性写入失败。")?;
            if pets::read_f32(m, self.ptr) != Some(self.value) {
                return Err("属性回读不一致。".into());
            }
        } else {
            pets::write_secure_pair(m, self.ptr, self.value)?;
            if pets::read_secure_pair(m, self.ptr, self.value, self.value) != Some(self.value) {
                return Err("生命属性回读不一致。".into());
            }
        }
        Ok(())
    }
}

// Caller owns a single stable frame. No prior-frame bytes or keys are ever
// replayed here. Journal only the bytes this transaction is allowed to touch.
pub(super) fn commit(m: &mut impl MemorySource, edits: &[Edit]) -> Result<()> {
    let mut changes = Vec::new();
    let mut seen = HashSet::new();
    for e in edits {
        let next = e.after;
        if !seen.insert(e.obj)
            || e.read(m) != Some(e.before)
            || !(0.01..=30.).contains(&next.scale)
            || !(0.001..=1e7).contains(&next.max_hp)
            || !next.hp.is_finite()
            || next.hp <= 0.
            || (next.hp > next.max_hp && (next.hp != e.before.hp || next.max_hp != e.before.max_hp))
        {
            return Err("生物状态已变化，未提交属性。".into());
        }
        if e.life_only {
            if next.max_hp != e.before.max_hp || next.scale != e.before.scale {
                return Err("该生物仅支持当前生命值。".into());
            }
            if e.before.hp != next.hp {
                let ptr = e.obj.checked_add(life::LIFE).ok_or(LOST)?;
                changes.push(Field {
                    ptr,
                    value: next.hp,
                    original: e.before.hp.to_le_bytes().to_vec(),
                });
            }
            continue;
        }
        // Raise the ceiling before healing, reduce health before lowering it.
        let mut fields = [
            (MAX, e.before.max_hp, next.max_hp),
            (HP, e.before.hp, next.hp),
            (SCALE, e.before.scale, next.scale),
        ];
        if next.max_hp < e.before.max_hp {
            fields.swap(0, 1)
        }
        for (offset, before, value) in fields {
            if before == value {
                continue;
            }
            let ptr = e.obj.checked_add(offset).ok_or(LOST)?;
            let n = if offset == SCALE { 4 } else { 8 };
            let original = m
                .read(ptr, n)
                .ok()
                .filter(|v| v.len() == n)
                .ok_or("无法保存改造前状态。")?;
            changes.push(Field {
                ptr,
                value,
                original,
            });
        }
    }
    let mut attempted = 0;
    let outcome = (|| -> Result<()> {
        for field in &changes {
            attempted += 1;
            field.apply(m)?;
        }
        if edits.iter().any(|e| e.read(m) != Some(e.after)) {
            return Err("改造回读失败。".into());
        }
        Ok(())
    })();
    if let Err(error) = outcome {
        let mut ok = true;
        for f in changes[..attempted].iter().rev() {
            if m.read(f.ptr, f.original.len()).as_ref().ok() != Some(&f.original) {
                let _ = m.write(f.ptr, &f.original);
                ok &= m.read(f.ptr, f.original.len()).as_ref().ok() == Some(&f.original);
            }
        }
        let note = if ok {
            "本次提交已回滚。"
        } else {
            "未确认完整回滚，请先在游戏内核对。"
        };
        return Err(format!("{error}{note}"));
    }
    Ok(())
}
