//! Adjacent files are observations, never proof that a serial spans two worlds.
//! Only explicit, differing fields from one reviewed pair become a local draft.
use super::{compare, digest, json, key, response, BTreeSet, File, Plan, Result, Source, Value};

#[tauri::command(async)]
pub(crate) fn compare_saved_residents(source: Source) -> Value {
    response(
        source.with_adjacent(&crate::save_roots(), |previous, current| {
            let delta = compare::files(previous, current)?;
            Ok(
                json!({"ok":true,"read_only":true,"live":false,"same_world_confirmed":false,
            "file":source.file(),"source_sha256":source.sha256(),"backup_sha256":digest(previous),
            "residents":delta}),
            )
        }),
    )
}

// Rows originate exclusively from compare::files, not a UI-provided diff.
// Indexing the deterministic order additionally binds the field kind and value.
fn selected(delta: &Value, serial: u32, indices: &[usize]) -> Result<Plan> {
    let changes = delta["changes"].as_array().ok_or("缺少居民差异")?;
    if serial == 0 || !(1..=super::PERSONAL_SKILL_TITLES.len() + 8).contains(&indices.len()) {
        return Err("请选择一名居民的技能或装备差异".into());
    }
    let mut plan = Plan {
        skills: vec![],
        equipment: vec![],
    };
    let mut seen = BTreeSet::new();
    for &index in indices {
        let row = changes.get(index).ok_or("所选差异已不存在")?;
        if !seen.insert(index) || row["serial"] != serial {
            return Err("不能混合不同居民或重复选择同一项".into());
        }
        let field = row["key"].as_str().ok_or("身份差异只能查看")?;
        let before = &row["before"];
        match row["kind"].as_str() {
            Some("skill")
                if super::PERSONAL_SKILL_TITLES
                    .iter()
                    .any(|(k, _)| *k == field) =>
            {
                let value = if before.is_null() {
                    None
                } else {
                    Some(
                        before
                            .as_f64()
                            .filter(|v| (0.0..=100_000.0).contains(v))
                            .ok_or("备份技能值超出方案范围")?,
                    )
                };
                plan.skills.push((field.to_string(), value));
            }
            Some("equipment") => {
                let id = if before.is_null() {
                    None
                } else {
                    Some(
                        before["id"]
                            .as_str()
                            .ok_or("备份装备编号无效")?
                            .to_ascii_lowercase(),
                    )
                };
                plan.equipment.push((field.to_string(), id));
            }
            _ => return Err("随身物品和未识别的技能只能查看".into()),
        }
    }
    Ok(plan)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn draft_saved_resident_fields(
    source: Source,
    backup_sha256: String,
    serial: u32,
    indices: Vec<usize>,
) -> Value {
    response(source.with_adjacent(&crate::save_roots(), |previous,current|{
        if digest(previous)!=backup_sha256 {
            return Err("相邻备份已变化，请重新对照".into());
        }
        let plan=selected(&compare::files(previous,current)?,serial,&indices)?;
        let document=serde_json::to_string(&File::new(plan)?).map_err(|e|e.to_string())?;
        Ok(json!({"ok":true,"read_only":true,"live":false,"file":source.file(),"source_sha256":source.sha256(),
            "backup_sha256":backup_sha256,"serial":serial,"name_key":key(&source,serial)?,
            "indices":indices,"document":document}))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resident_plan::disk::{residents, tests::source};
    #[test]
    fn selected_fields_preserve_empty_zero_and_identity_boundaries() {
        let id = super::super::PERSONAL_SKILL_TITLES[0].0;
        let delta = json!({"changes":[
            {"serial":2,"kind":"skill","key":id,"before":0.0},
            {"serial":2,"kind":"equipment","key":"helmet","before":null},
            {"serial":2,"kind":"carried","key":"hat","before":2},
            {"serial":3,"kind":"skill","key":id,"before":null},
            {"serial":4,"kind":"identity","before":null},
            {"serial":2,"kind":"equipment","key":"boots","before":{"id":"shoes"}},
        ]});
        let plan = selected(&delta, 2, &[0, 1, 5]).unwrap();
        assert_eq!(plan.skills, vec![(id.into(), Some(0.))]);
        assert_eq!(
            plan.equipment,
            vec![
                ("helmet".into(), None),
                ("boots".into(), Some("shoes".into()))
            ]
        );
        assert_eq!(
            selected(&delta, 3, &[3]).unwrap().skills,
            vec![(id.into(), None)]
        );
        for choices in [vec![], vec![2], vec![0, 0], vec![0, 3], vec![55]] {
            assert!(selected(&delta, 2, &choices).is_err());
        }
        assert!(selected(&delta, 4, &[4]).is_err());
    }
    #[test]
    fn configured_adjacent_rosters_and_stale_sources() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _isolated = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let mut totals = [0usize; 7];
        let mut proved = false;
        for path in crate::save_map::paths(&roots) {
            let raw = std::fs::read(&path).unwrap();
            let Ok(previous) = std::fs::read(path.with_extension("sav.bak")) else {
                continue;
            };
            let src = source(&path, &raw);
            let r = compare_saved_residents(src.clone());
            assert_eq!(r["ok"], true, "{}", r["error"]);
            assert_eq!(r["same_world_confirmed"], false);
            assert_eq!(r["source_sha256"], digest(&raw));
            assert_eq!(r["backup_sha256"], digest(&previous));
            let data = &r["residents"];
            assert_eq!(data["after"], residents::decode(&raw).unwrap().len());
            totals[0] += 1;
            totals[1] += data["before"].as_u64().unwrap() as usize;
            totals[2] += data["after"].as_u64().unwrap() as usize;
            for (i, item) in data["changes"].as_array().unwrap().iter().enumerate() {
                totals[match item["kind"].as_str().unwrap() {
                    "skill" => 3,
                    "equipment" => 4,
                    "identity" => 5,
                    "carried" => 6,
                    _ => unreachable!(),
                }] += 1;
                if proved || !matches!(item["kind"].as_str(), Some("skill" | "equipment")) {
                    continue;
                }
                let serial = item["serial"].as_u64().unwrap() as u32;
                if selected(data, serial, &[i]).is_err() {
                    continue;
                }
                let draft =
                    draft_saved_resident_fields(src.clone(), digest(&previous), serial, vec![i]);
                assert_eq!(draft["ok"], true, "{}", draft["error"]);
                let plan = File::parse(draft["document"].as_str().unwrap()).unwrap();
                assert_eq!(plan, selected(data, serial, &[i]).unwrap());
                assert_eq!(
                    draft_saved_resident_fields(src.clone(), "d".repeat(64), serial, vec![i])["ok"],
                    false
                );
                assert_eq!(
                    draft_saved_resident_fields(
                        src.clone(),
                        digest(&previous),
                        serial + 1,
                        vec![i]
                    )["ok"],
                    false
                );
                proved = true;
            }
        }
        eprintln!(
            "pairs,backup,current,skill,gear,identity,cargo {totals:?} one-field draft {proved}"
        );
        assert!(totals[0] > 0);
    }
}
