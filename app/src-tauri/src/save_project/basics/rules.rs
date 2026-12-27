//! Resolve rule targets on one verified save. A second read on acceptance
//! binds both the source and any requested backup to the displayed result.
use super::{
    growth, inventory_copy, json, save_table, standard_cycle, Edit, Field, Frame, Result, Source,
    Value, CYCLE,
};
use crate::{
    rule_trial::{
        disk::{for_save, FileRule},
        Rule,
    },
    save_project::{failure, Plan, Review},
    save_snapshots::digest,
};
use std::{collections::BTreeMap, path::PathBuf};

#[cfg(test)]
mod tests;

fn preview(
    source: &Source,
    rules: &[FileRule],
    raw: &[u8],
    backup: Option<&[u8]>,
) -> Result<Value> {
    let current = Frame::read(raw)?;
    let old = backup.map(Frame::read).transpose()?;
    let capture = |f| old.as_ref().ok_or("缺少对应世界的相邻备份")?.value((f, 0));
    let value = |f| current.value((f, 0));
    let mut items = BTreeMap::new();
    if rules.iter().any(|r| r.item().is_some()) {
        for record in save_table(raw, false)? {
            if items
                .insert(record.id.to_ascii_lowercase(), record)
                .is_some()
            {
                return Err("存档有重复物品，无法核对保底或定量规则".into());
            }
        }
    }
    // Resolve limits before independent targets. A cap rule must never
    // implicitly change the current amount, even if the rules are reordered.
    let cap = if rules.iter().any(|r| r.domain() == "maximum") {
        let limit = capture(Field::Maximum)?;
        if value(Field::Mana)? > limit {
            return Err("存档法力已超过备份上限，不能仅回填上限".into());
        }
        Some(limit)
    } else if rules.iter().any(|r| r.domain() == "mana") {
        Some(value(Field::Maximum)?)
    } else {
        None
    };
    let mut rows = Vec::new();
    let mut plan = Plan::default();
    let mut stock = Vec::new();
    for r in rules {
        if let Some(id) = r.item() {
            let item = items
                .get(id)
                .ok_or_else(|| format!("所选世界没有物品 {id}，未生成方案"))?;
            if !(0..=inventory_copy::MAX).contains(&item.value) {
                return Err(format!("存档的 {id} 数量越界"));
            }
            let after = r.target(item.value as f64, None, None)? as i64;
            if after != item.value {
                stock.push(inventory_copy::Change {
                    id: item.id.clone(),
                    before: item.value,
                    after,
                });
            }
            rows.push(json!({"id":r.id(),"field":"item","item":item.id,"before":item.value,"after":after,"reference":null}));
            continue;
        }
        let field = match r.domain() {
            "gold" => Field::Gold,
            "mana" => Field::Mana,
            "maximum" => Field::Maximum,
            "xp" => Field::Xp,
            "game_time" => Field::Time,
            _ => return Err("不支持的存档参数".into()),
        };
        let before = value(field)?;
        let anchor = r.capture().then(|| capture(field)).transpose()?;
        let limit = if field == Field::Mana { cap } else { None };
        match field {
            Field::Time if !standard_cycle() || before >= CYCLE as f64 => {
                return Err("未核对标准昼夜周期，不能调整存档时刻".into())
            }
            Field::Xp
                if !growth::standard_levels() || capture(Field::Level)? != value(Field::Level)? =>
            {
                return Err("等级表未确认或备份等级不同，不能回填累计经验".into())
            }
            Field::Mana if r.capture() && capture(Field::Maximum)? != value(Field::Maximum)? => {
                return Err("法力上限与备份不同，不能回填当前法力".into())
            }
            _ => {}
        }
        let target = r.target(before, anchor, limit)?;
        let after = match field {
            Field::Mana | Field::Maximum | Field::Time => f64::from(target as f32),
            _ => target,
        };
        if after != before {
            plan.basics.push(Edit {
                field,
                serial: 0,
                before,
                after,
            });
        }
        rows.push(json!({"id":r.id(),"field":field,"item":null,"before":before,"after":after,"reference":anchor}));
    }
    let changed = plan.basics.len() + stock.len();
    if !stock.is_empty() {
        plan.inventory = Some(inventory_copy::reviewed_document(raw, source, &stock)?);
    }
    let reviewed = if changed == 0 {
        None
    } else {
        Some(Review::build(source, raw, plan)?.info())
    };
    Ok(
        json!({"ok":true,"read_only":true,"applied":false,"source":source,
        "backup_sha256":backup.map(digest),"rows":rows,"changed":changed,"cap":cap,"review":reviewed}),
    )
}

fn prepare(
    roots: &[PathBuf],
    source: &Source,
    rules: &[Rule],
    expected: Option<&str>,
) -> Result<Value> {
    let list = for_save(rules)?;
    let mut out = if list.iter().any(FileRule::capture) {
        source.with_adjacent(roots, |backup, current| {
            preview(source, &list, current, Some(backup))
        })?
    } else {
        let bytes = source.read(roots)?;
        let out = preview(source, &list, &bytes, None)?;
        if source.read(roots)? != bytes {
            return Err("存档已变化，请重新选择".into());
        }
        out
    };
    let stamp = digest(&serde_json::to_vec(&(rules, &out)).map_err(|e| e.to_string())?);
    if expected.is_some_and(|v| v != stamp) {
        return Err("规则、存档或相邻备份已变化，请重新核对".into());
    }
    out["stamp"] = json!(stamp);
    Ok(out)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_save_rules(
    source: Source,
    rules: Vec<Rule>,
    expected: Option<String>,
) -> Value {
    prepare(&crate::save_roots(), &source, &rules, expected.as_deref()).unwrap_or_else(failure)
}
