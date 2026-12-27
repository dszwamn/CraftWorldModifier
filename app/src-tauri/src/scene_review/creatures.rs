//! Only verified non-resident classes participate. A manager slot is not
//! identity by itself. A reordered list can be compared but not selected
//! through a stale slot.
use super::*;

pub(super) fn read(f: &mut Frame, raw: &Value) -> Result<Value> {
    if raw["pid"] != f.pid || raw["creatures_error"].is_string() {
        return Err("生物列表不可读或来源已变化".into());
    }
    let list = raw["creatures"].as_array().ok_or("生物名单缺失")?;
    let unknown = raw["unclassified_count"].as_u64().ok_or("未分类数量未知")?;
    let mut entries = BTreeSet::new();
    let mut identities = BTreeSet::new();
    let mut rows = Vec::new();
    for row in list {
        let text = |key: &str| {
            row[key]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("生物标识缺失")
        };
        let (entry, object, id, category) = (
            text("entry")?,
            text("object")?,
            text("id")?,
            text("category")?,
        );
        if !matches!(category, "monster" | "other")
            || !entries.insert(entry)
            || !identities.insert(object)
        {
            return Err("发现重复或无法核对类别的生物，已停止整组试算".into());
        }
        let key = digest(
            json!([object, id, category, text("vtable")?])
                .to_string()
                .as_bytes(),
        );
        let hp = row["hp"]
            .as_f64()
            .filter(|n| n.is_finite() && (0.0..=10_000_000.0).contains(n));
        let name = text("name")?;
        f.row(
            key.clone(),
            format!("{} · {}", name, entry),
            json!({"entry":entry,"hp":hp,"category":category}),
        )?;
        rows.push(json!({"key":key,"entry":entry,"object":object,"id":id,"category":category,"name":name,"hp":hp}));
    }
    f.row("unclassified".into(), "未分类记录".into(), json!(unknown))?;
    Ok(
        json!({"rows":rows,"unclassified":unknown,"pets":raw["pets"].as_array().map(Vec::len),
        "dwarves":raw["dwarves"].as_array().map(Vec::len),"skipped":raw["dwarves_skipped"]}),
    )
}

pub(super) fn plan(
    f: &Frame,
    current: &Frame,
    category: &str,
    selection: Option<&[String]>,
) -> Result<Value> {
    if !matches!(category, "monster" | "other") {
        return Err("只允许单独试算怪物或其他生物".into());
    }
    let delta = current.differences(f)?;
    let list = f.data["rows"].as_array().ok_or("生物名单缺失")?;
    let targets = list
        .iter()
        .filter(|r| r["category"] == category)
        .filter_map(|r| Some((r["key"].as_str()?, r)))
        .collect::<BTreeMap<_, _>>();
    let keys = match selection {
        Some(s) => {
            let keys = s.iter().map(String::as_str).collect::<BTreeSet<_>>();
            if keys.len() != s.len() || !keys.iter().all(|k| targets.contains_key(*k)) {
                return Err("选中记录重复、不在本类或已失效，请刷新名单".into());
            }
            keys
        }
        None => targets.keys().copied().collect(),
    };
    if keys.is_empty() {
        return Err("当前范围没有目标，请先选择生物".into());
    }
    if selection.is_none()
        && delta
            .iter()
            .any(|d| d["after"]["category"] == category && d["status"] == "added")
    {
        return Err("本类已有新成员，请重新读取后再选择整类".into());
    }
    let mut changes = Vec::new();
    let mut skipped = Vec::new();
    for &k in &keys {
        let row = targets[k];
        let now = current
            .rows
            .get(k)
            .map(|v| &v.1)
            .ok_or("选中的生物已离场或被替换，已停止整组试算")?;
        if now["entry"] != row["entry"] || now["category"] != category || now["hp"] != row["hp"] {
            return Err("目标位置、类别或生命已变化，请再读并对照".into());
        }
        if let Some(hp) = row["hp"].as_f64().filter(|n| *n > 0.) {
            changes.push(json!({"key":k,"before":hp,"after":0}));
        } else {
            skipped
                .push(json!({"key":k,"reason":if row["hp"].is_null(){"生命未知"}else{"已为零"}}));
        }
    }
    Ok(
        json!({"changes":changes,"skipped":skipped,"category":category,"whole":selection.is_none(),
        "selected":keys.len(),"preserved":list.len()-keys.len(),"unknown":f.data["unclassified"],
        "other_changes":delta.len(),"irreversible":true}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(rows: Value) -> Result<Frame> {
        let mut f = Frame {
            pid: 42,
            ..Default::default()
        };
        f.data = read(
            &mut f,
            &json!({"pid":42,"creatures":rows,"unclassified_count":7}),
        )?;
        Ok(f)
    }
    fn raw() -> Value {
        json!([
            {"category":"monster","id":"a","name":"A","vtable":"v","entry":"a1","object":"obj1","hp":1.25},
            {"category":"monster","id":"a","name":"A","vtable":"v","entry":"a2","object":"obj2","hp":null},
            {"category":"monster","id":"b","name":"B","vtable":"v2","entry":"a3","object":"obj3","hp":0},
            {"category":"other","id":"x","name":"X","vtable":"v3","entry":"a4","object":"obj4","hp":34.}
        ])
    }
    #[test]
    fn category_selection_unknown_and_unselected_are_distinct() {
        let f = sample(raw()).unwrap();
        let r = plan(&f, &f, "monster", None).unwrap();
        assert_eq!(r["selected"], 3);
        assert_eq!(r["preserved"], 1);
        assert_eq!(r["unknown"], 7);
        assert_eq!(r["changes"][0]["before"], 1.25);
        assert_eq!(r["skipped"].as_array().unwrap().len(), 2);
        let key = f.data["rows"][0]["key"].as_str().unwrap().to_owned();
        let sel = Some(std::slice::from_ref(&key));
        let mut fresh = raw();
        fresh[3]["hp"] = json!(30);
        let next = sample(fresh).unwrap();
        let r = plan(&f, &next, "monster", sel).unwrap();
        assert_eq!(r["selected"], 1);
        assert_eq!(r["preserved"], 3);
        assert_eq!(r["other_changes"], 1);
        assert!(plan(&f, &f, "other", sel).is_err());
        assert!(plan(&f, &f, "monster", Some(&[key.clone(), key])).is_err());
        assert!(plan(&f, &f, "monster", Some(&[])).is_err());
        assert!(plan(&f, &f, "pet", None).is_err());
    }
    #[test]
    fn replaced_missing_moved_or_changed_target_is_never_reselected() {
        let f = sample(raw()).unwrap();
        for (k, v) in [
            ("hp", json!(2.)),
            ("entry", json!("moved")),
            ("object", json!("new")),
            ("vtable", json!("v4")),
        ] {
            let mut r = raw();
            r[0][k] = v;
            assert!(plan(&f, &sample(r).unwrap(), "monster", None).is_err());
        }
        let mut r = raw();
        r[1]["object"] = json!("obj1");
        assert!(sample(r).is_err());
        let mut r = raw();
        r[1]["category"] = json!("dwarf");
        assert!(sample(r).is_err());
        let mut r = raw();
        r.as_array_mut().unwrap().remove(0);
        let left = sample(r).unwrap();
        assert!(plan(&f, &left, "monster", None).is_err());
        assert!(plan(&left, &f, "monster", None).is_err());
    }
}
