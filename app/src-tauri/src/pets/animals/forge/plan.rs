use super::{
    roster::{Actor, List},
    stats::{Changes, Effect},
    *,
};
use std::time::{Duration, Instant};

pub(super) const EXPIRED: &str = "改造预览已过期，请重新预览。";
pub(super) const TIMEOUT: Duration = Duration::from_secs(90);
pub(super) struct Subject {
    pub actor: Actor,
    pub effect: Effect,
}
pub(super) struct Review {
    pub owner: World,
    pub spec: Changes,
    pub subjects: Vec<Subject>,
    pub created: Instant,
    pub key: String,
}

impl Review {
    pub fn prepare(
        owner: World,
        list: List,
        keys: Vec<String>,
        spec: Changes,
        nonce: u64,
    ) -> Result<Self> {
        spec.check()?;
        if keys.is_empty() || keys.len() > 20_000 {
            return Err("请勾选要改造的生物。".into());
        }
        let mut indexed: HashMap<_, _> = list
            .rows
            .into_iter()
            .map(|r| (r.identity.key.clone(), r))
            .collect();
        let mut serials = HashSet::new();
        let mut ids = HashSet::new();
        let mut subjects = Vec::with_capacity(keys.len());
        for key in &keys {
            let actor = indexed
                .remove(key)
                .ok_or("名单已变化或目标重复，请刷新并重新勾选。")?;
            let id = &actor.identity;
            if !serials.insert(id.serial) || !ids.insert(id.obj) {
                return Err("同一生物不能重复改造。".into());
            }
            if id.origin == roster::Origin::Life && (spec.scale.is_some() || spec.max_hp.is_some())
            {
                return Err(format!("#{} 仅支持调整当前生命或按上限补满。", id.serial));
            }
            if let Some(reason) = actor.reason() {
                return Err(format!("#{} · {reason}", id.serial));
            }
            let effect =
                Effect::new(actor.stats, spec).map_err(|e| format!("#{} · {e}", id.serial))?;
            subjects.push(Subject { actor, effect });
        }
        let key = crate::save_snapshots::digest(
            format!("forge/{nonce}/{}/{:?}/{:?}", owner.token, keys, spec).as_bytes(),
        );
        Ok(Self {
            owner,
            spec,
            subjects,
            created: Instant::now(),
            key,
        })
    }
    pub fn view(&self) -> Value {
        let rows: Vec<_> = self
            .subjects
            .iter()
            .map(|subject| {
                let a = &subject.actor;
                json!({"key":a.identity.key,"id":a.identity.id,"serial":a.identity.serial,
              "before":subject.effect.original, "after":subject.effect.target})
            })
            .collect();
        json!({"ok":true,"pid":self.owner.pid,"world_session":self.owner.token,"read_only":true,
            "executed":false,"key":self.key,"changes":self.spec,"rows":rows,
            "expires_in":TIMEOUT.as_secs()})
    }
    pub fn confirm(&self, key: &str, owner: &World, count: usize, confirmed: bool) -> Result<()> {
        if !confirmed
            || key != self.key
            || count != self.subjects.len()
            || owner != &self.owner
            || self.created.elapsed() >= TIMEOUT
        {
            return Err(EXPIRED.into());
        }
        Ok(())
    }
}
