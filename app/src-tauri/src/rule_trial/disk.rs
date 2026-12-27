//! One-shot projection only. A capture uses the adjacent backup as its
//! explicit reference, never a process value, a session token or a sample.
use super::{project, validate, Entry, Result, Rule};

pub(crate) struct FileRule(Entry);

pub(crate) fn for_save(rules: &[Rule]) -> Result<Vec<FileRule>> {
    if rules.iter().any(|r| r.base.is_some()) {
        return Err("存档规则不接受样例值，请按所选世界重算".into());
    }
    validate(rules)?
        .into_iter()
        .map(|e| {
            if e.spec.group != "资源" && e.spec.key != "game_time" {
                return Err(format!("{} 不支持存档副本", e.spec.title));
            }
            Ok(FileRule(e))
        })
        .collect()
}

impl FileRule {
    pub(crate) fn id(&self) -> String {
        self.0.rule.id()
    }
    pub(crate) fn domain(&self) -> &'static str {
        self.0.spec.domain
    }
    pub(crate) fn item(&self) -> Option<&str> {
        self.0.rule.item.as_deref()
    }
    pub(crate) fn capture(&self) -> bool {
        self.0.spec.kind == "capture"
    }
    pub(crate) fn target(
        &self,
        value: f64,
        reference: Option<f64>,
        cap: Option<f64>,
    ) -> Result<f64> {
        if self.capture() != reference.is_some() || (self.domain() == "mana") != cap.is_some() {
            return Err("缺少备份读数或法力上限".into());
        }
        let result = project(
            &self.0,
            value,
            reference.unwrap_or(value),
            cap.unwrap_or(0.),
            None,
        )?;
        result["projected"]
            .as_f64()
            .ok_or_else(|| "存档目标值无效".into())
    }
}
