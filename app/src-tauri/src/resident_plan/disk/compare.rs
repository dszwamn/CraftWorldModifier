//! Compare visible resident fields only. Slots, skills and carried items have
//! different notions of "empty"; do not convert a missing skill to zero.
use super::{
    field_label, json, name, residents, same_keys, title_with, BTreeMap, BTreeSet, Resident,
    Result, Value,
};

fn identity(r: &Resident) -> Value {
    json!({"name":name(r),"female":r.female,"index":r.name_index,"custom":r.custom_name})
}

fn carried(r: &Resident) -> BTreeMap<&str, usize> {
    let mut items = BTreeMap::new();
    for id in &r.carried {
        *items.entry(id.as_str()).or_default() += 1;
    }
    items
}

fn compare_fields(
    a: &Resident,
    b: &Resident,
    names: &std::collections::HashMap<String, String>,
    changes: &mut Vec<Value>,
) {
    let display = name(a);
    let mut append = |kind: &str, key: &str, label: &str, before: Value, after: Value| {
        if before != after {
            changes.push(
                json!({"serial":a.serial,"name":display,"kind":kind,"key":key,
                "label":label,"before":before,"after":after}),
            );
        }
    };
    let keys = a
        .skills
        .iter()
        .chain(&b.skills)
        .map(|s| s.id.as_str())
        .collect::<BTreeSet<_>>();
    for id in keys {
        let value = |p: &Resident| {
            json!(p
                .skills
                .iter()
                .find(|s| s.id == id)
                .map(|s| f64::from(s.value)))
        };
        append("skill", id, field_label("skill", id), value(a), value(b));
    }
    let gear = |id: &str| {
        if id.is_empty() {
            Value::Null
        } else {
            json!({"id":id,"title":title_with(names, id)})
        }
    };
    // The decoder always emits exactly the eight named slots in SLOT_KEYS order.
    for ((slot, old), (_, new)) in a.equipment.iter().zip(&b.equipment) {
        if old != new {
            append(
                "equipment",
                slot,
                field_label("equipment", slot),
                gear(old),
                gear(new),
            );
        }
    }
    let left = carried(a);
    let right = carried(b);
    for key in left
        .keys()
        .chain(right.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        append(
            "carried",
            key,
            &title_with(names, key),
            json!(left.get(key).copied().unwrap_or_default()),
            json!(right.get(key).copied().unwrap_or_default()),
        );
    }
}

pub(crate) fn compare(before: &[Resident], after: &[Resident]) -> Result<Value> {
    let left: BTreeMap<_, _> = before.iter().map(|r| (r.serial, r)).collect();
    let right: BTreeMap<_, _> = after.iter().map(|r| (r.serial, r)).collect();
    if left.len() != before.len() || right.len() != after.len() {
        return Err("存档内的居民序号重复，不能逐人对照".into());
    }
    let (mut matched, mut old_only, mut new_only, mut conflicts) = (0, 0, 0, 0);
    let names = crate::item_display_names(&crate::read_config());
    let mut changes = Vec::new();
    for serial in left
        .keys()
        .chain(right.keys())
        .copied()
        .collect::<BTreeSet<_>>()
    {
        let a = left.get(&serial).copied();
        let b = right.get(&serial).copied();
        match (a, b) {
            (Some(old), Some(new)) if same_keys(old, new) => {
                matched += 1;
                compare_fields(old, new, &names, &mut changes);
            }
            _ => {
                match (a, b) {
                    (None, _) => new_only += 1,
                    (_, None) => old_only += 1,
                    _ => conflicts += 1,
                }
                changes.push(json!({"serial":serial,"kind":"identity","before":a.map(identity),"after":b.map(identity)}));
            }
        }
        if changes.len() > 20_000 {
            return Err("居民差异超过两万条，已停止逐项对照".into());
        }
    }
    Ok(
        json!({"ok":true,"before":before.len(),"after":after.len(),"matched":matched,"old_only":old_only,
        "new_only":new_only,"conflicts":conflicts,"changes":changes}),
    )
}

pub(crate) fn files(a: &[u8], b: &[u8]) -> Result<Value> {
    let left = residents::decode(a).map_err(|e| format!("前一份存档：{e}"))?;
    if a == b {
        return compare(&left, &left);
    }
    let right = residents::decode(b).map_err(|e| format!("后一份存档：{e}"))?;
    compare(&left, &right)
}

#[cfg(test)]
mod tests;
