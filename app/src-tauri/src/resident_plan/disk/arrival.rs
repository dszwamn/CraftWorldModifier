//! Match a proposed resident against records found only in the selected
//! world. A proposal can draft skills for one explicit serial. It never
//! creates a worker or changes the name, gender, gear or existing roster.
use super::{
    compare, digest, hash, json, key, name as display, residents, response, File, PathBuf, Plan,
    Result, Source, Value,
};
use crate::dwarf_spawn::{candidate, NameChoice, SkillChoice};
use crate::save_map::CatalogWorld;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Choice {
    stamp: String,
    serial: u32,
    fields: Vec<usize>,
}

fn draft(rows: &[Value], choice: Choice, stamp: &str) -> Result<Value> {
    if choice.stamp != stamp || choice.serial == 0 {
        return Err("方案、存档或备份已变化，请重新对照".into());
    }
    let skills = rows
        .iter()
        .find(|r| r["serial"] == choice.serial)
        .and_then(|r| r["skills"].as_array())
        .ok_or("请选择仅在当前文件出现的居民")?;
    if choice.fields.is_empty()
        || choice.fields.len() > 3
        || choice.fields.windows(2).any(|v| v[0] >= v[1])
    {
        return Err("请按顺序勾选一至三项不同的技能".into());
    }
    let mut plan = Plan {
        skills: Vec::new(),
        equipment: Vec::new(),
    };
    for &index in &choice.fields {
        let s = skills
            .get(index)
            .filter(|s| s["changed"] == true)
            .ok_or("所选技能不存在或目标未变化")?;
        plan.skills.push((
            s["id"].as_str().ok_or("缺少技能标识")?.to_string(),
            Some(s["target"].as_f64().ok_or("缺少技能目标")?),
        ));
    }
    let document = serde_json::to_string(&File::new(plan)?).map_err(|e| e.to_string())?;
    Ok(json!({"serial":choice.serial,"fields":choice.fields,"document":document}))
}

fn review(
    source: &Source,
    roots: &[PathBuf],
    wanted: &Value,
    choice: Option<Choice>,
) -> Result<Value> {
    source.with_adjacent(roots, |previous, current| {
        let old = residents::decode(previous)?;
        let now = residents::decode(current)?;
        let diff = compare::compare(&old, &now)?;
        let arrival_days = crate::saved_chronicle::arrivals(previous, current);
        let mut rows = Vec::new();
        for row in &now {
            if old.iter().any(|r| r.serial == row.serial) {
                continue;
            }
            let mut skills = Vec::new();
            for s in wanted["skills"].as_array().ok_or("缺少技能表")? {
                let goal = s["value"].as_f64().ok_or("缺少技能值")?;
                let existing = row.skills.iter().find(|v| s["id"] == v.id).map(|v| v.value);
                skills.push(json!({"id":s["id"],"target":goal,"actual":existing.map(f64::from),
                    "changed":existing!=Some(goal as f32)}));
            }
            let title = display(row);
            let gender = if row.female {"女"} else {"男"};
            let exact = row.custom_name.is_empty() && wanted["index"] == row.name_index
                && wanted["gender"] == gender && wanted["name"] == title;
            rows.push(json!({"serial":row.serial,"name_key":key(source,row.serial)?,"name":title,
                "gender":gender,"index":row.name_index,"custom":!row.custom_name.is_empty(),
                "same_name":now.iter().filter(|r|display(r)==title).count(),
                "arrival_days":arrival_days.get(&(row.name_index,row.female)).map_or(&[][..],Vec::as_slice),
                "exact":exact,"skills":skills}));
        }
        if diff["new_only"] != rows.len() {
            return Err("当前名单与备份的差异计数不一致".into());
        }
        let before = digest(previous);
        let stamp = hash(&("saved-arrival/1", source, &before, wanted, &rows))?;
        let selected = choice.map(|c| draft(&rows,c,&stamp)).transpose()?;
        Ok(json!({"ok":true,"read_only":true,"applied":false,"live":false,"same_world_confirmed":false,
            "source":source,"backup_sha256":before,"stamp":stamp,"candidate":wanted,"before":old.len(),
            "after":now.len(),"common":diff["matched"],"left":diff["old_only"],"conflicts":diff["conflicts"],
            "rows":rows,"selection":selected}))
    })
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn review_saved_arrival(
    world: CatalogWorld,
    name: NameChoice,
    skills: Vec<SkillChoice>,
    selection: Option<Choice>,
) -> Value {
    response((|| {
        let wanted = candidate(name, skills)?;
        let roots = crate::save_roots();
        let source = Source::selected(&world.bind(&roots)?);
        review(&source, &roots, &wanted, selection)
    })())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resident_plan::disk::{
        preview_saved_resident_plan, read_saved_resident_plan, tests::source,
    };
    #[test]
    fn only_changed_skills_for_the_chosen_arrival_can_be_drafted() {
        let rows = [json!({"serial":17,"skills":[
            {"id":"miner","target":0.0,"changed":true},
            {"id":"carpenter","target":15.0,"changed":false},
            {"id":"swordsman","target":12.0,"changed":true}
        ]})];
        let request = |serial, fields| Choice {
            serial,
            fields,
            stamp: "confirmed".into(),
        };
        let result = draft(&rows, request(17, vec![0, 2]), "confirmed").unwrap();
        let plan = File::parse(result["document"].as_str().unwrap()).unwrap();
        assert_eq!(
            plan.skills,
            vec![("miner".into(), Some(0.)), ("swordsman".into(), Some(12.))]
        );
        assert!(plan.equipment.is_empty());
        for v in [
            vec![],
            vec![3],
            vec![0, 0],
            vec![2, 0],
            vec![1],
            vec![0, 1, 2, 3],
        ] {
            assert!(draft(&rows, request(17, v), "confirmed").is_err());
        }
        assert!(draft(&rows, request(20, vec![0]), "confirmed").is_err());
        assert!(draft(&rows, request(17, vec![0]), "stale").is_err());
    }

    #[test]
    fn configured_newcomers_preserve_the_existing_roster_and_gear() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _isolation = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let mut stats = [0usize; 5];
        for path in crate::save_map::paths(&roots) {
            let raw = std::fs::read(&path).unwrap();
            let Ok(before) = std::fs::read(path.with_extension("sav.bak")) else {
                continue;
            };
            let src = source(&path, &raw);
            let previous = residents::decode(&before).unwrap();
            let current = residents::decode(&raw).unwrap();
            let expected = current
                .iter()
                .filter(|p| !previous.iter().any(|v| v.serial == p.serial))
                .collect::<Vec<_>>();
            let person = expected.first().copied();
            let gender = if person.is_some_and(|p| p.female) {
                "female"
            } else {
                "male"
            };
            let index = person.map_or(0, |p| p.name_index);
            let id = person
                .and_then(|p| p.skills.first())
                .map_or(crate::PSK_ORDER[0], |v| &v.id);
            let target = if person
                .and_then(|p| p.skills.first())
                .is_some_and(|v| v.value == 22.)
            {
                23.
            } else {
                22.
            };
            let name = serde_json::from_value(json!({"gender":gender,"index":index})).unwrap();
            let skill = serde_json::from_value(json!({"id":id,"value":target})).unwrap();
            let wanted = candidate(name, vec![skill]).unwrap();
            let inspect = |selection| review(&src, &roots, &wanted, selection);
            let r = inspect(None).unwrap();
            assert_eq!(r["rows"].as_array().unwrap().len(), expected.len());
            assert_eq!(r["before"], previous.len());
            assert_eq!(r["after"], current.len());
            assert_eq!(r["selection"], Value::Null);
            assert_eq!(r["backup_sha256"], digest(&before));
            stats[0] += 1;
            stats[1] += previous.len();
            stats[2] += current.len();
            stats[3] += expected.len();
            if let Some(v) = person {
                let serial = v.serial;
                assert_eq!(r["rows"][0]["serial"], serial);
                assert_eq!(r["rows"][0]["exact"], v.custom_name.is_empty());
                let choose = |n| {
                    Some(Choice {
                        serial: n,
                        stamp: r["stamp"].as_str().unwrap().into(),
                        fields: vec![0],
                    })
                };
                if let Some(prior) = previous.first() {
                    assert!(inspect(choose(prior.serial)).is_err());
                }
                let result = inspect(choose(serial)).unwrap();
                let doc = result["selection"]["document"].as_str().unwrap();
                let plan = File::parse(doc).unwrap();
                assert!(plan.equipment.is_empty());
                assert_eq!(plan.skills, vec![(id.into(), Some(target))]);
                let frame = read_saved_resident_plan(src.clone(), serial);
                let preview = preview_saved_resident_plan(
                    src.clone(),
                    serial,
                    frame["stamp"].as_str().unwrap().into(),
                    None,
                    Some(doc.into()),
                );
                assert_eq!(preview["ok"], true, "{}", preview["error"]);
                assert_eq!(preview["changes"].as_array().unwrap().len(), 1);
                eprintln!("arrivals: {} {} -> {} serial {} name #{} gender {} skill {} target {} whole copy {} blocked {}",src.file(),previous.len(),current.len(),serial,index,gender,id,target,preview["copy"].is_object(),preview["copy_blocked"]);
                if preview["copy"].is_object() {
                    stats[4] += 1;
                }
                assert_eq!(std::fs::read(&path).unwrap(), raw);
                assert_eq!(
                    std::fs::read(path.with_extension("sav.bak")).unwrap(),
                    before
                );
            }
        }
        eprintln!("pairs before after new_only drafts {stats:?}");
        assert!(stats[0] > 0);
    }
}
