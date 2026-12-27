//! Compare a named candidate with a later live roster. Only the private
//! in-memory baseline has authority over identity, not a browser-supplied index.
use super::{hash, json, Mutex, Reading, Result, Value};
use crate::dwarf_spawn::{candidate, NameChoice, SkillChoice};
use std::collections::BTreeSet;

struct Observation {
    world: String,
    ids: BTreeSet<String>,
    candidate: Value,
    token: String,
    used: bool,
}
static PREVIOUS: Mutex<Option<Observation>> = Mutex::new(None);

pub(super) fn identity(d: &crate::DwarfRow) -> String {
    hash(&json!([d.address, d.native_name, d.gender_id]))
}

fn fail(error: String) -> Value {
    json!({"ok":false,"applied":false,"read_only":true,"error":error})
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn preview_arrival(
    revision: String,
    name: NameChoice,
    skills: Vec<SkillChoice>,
) -> Value {
    let preview = || -> Result<Value> {
        let wanted = candidate(name, skills)?;
        let (r, rows) = Reading::read()?;
        if revision != r.signature || r.skipped != 0 {
            return Err("居民名单已变化，请重新核对新增方案".into());
        }
        let after = rows.len() + 1;
        let duplicates = rows
            .iter()
            .filter(|d| wanted["name"] == d.native_name)
            .count();
        let ids = rows.iter().map(identity).collect::<BTreeSet<_>>();
        if ids.len() != rows.len() {
            return Err("现有居民身份重复".into());
        }
        let token = crate::save_snapshots::unique_id();
        let result = json!({"ok":true,"applied":false,"read_only":true,"pid":r.pid,"before":rows.len(),"after":after,
            "candidate":wanted,"same_name":duplicates,"token":token});
        *PREVIOUS.lock().map_err(|_| "观察记录不可读")? = Some(Observation {
            world: r.world,
            ids,
            candidate: wanted,
            token,
            used: false,
        });
        Ok(result)
    };
    preview().unwrap_or_else(fail)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn apply_arrival(token: String) -> Value {
    let run = || -> Result<Value> {
        let mut lock = PREVIOUS.lock().map_err(|_| "观察记录不可读")?;
        let observation = lock
            .as_mut()
            .filter(|value| value.token == token)
            .ok_or("方案已失效，请重新核对")?;
        if observation.used {
            return Err("该新增居民方案已经提交过，请先重新核对".into());
        }
        let (before_reading, before_rows) = Reading::read()?;
        if observation.world != before_reading.world {
            *lock = None;
            return Err("世界已切换，已清除新增居民方案".into());
        }
        let before_ids = before_rows.iter().map(identity).collect::<BTreeSet<_>>();
        if before_ids != observation.ids {
            *lock = None;
            return Err("居民名单已经变化，请重新核对新增方案".into());
        }
        let candidate = observation.candidate.clone();
        let native = crate::dwarf_spawn::spawn_candidate(&candidate);
        if native["ok"] != true {
            return Ok(json!({
                "ok": false, "applied": false, "read_only": false,
                "submitted": native["request_state"] == "submitted_unconfirmed" || native["queued"] == true,
                "confirmed": false, "retry_safe": native["retry_safe"].as_bool().unwrap_or(false),
                "error": native.get("error").cloned().unwrap_or_else(|| json!("新增居民失败")),
                "native": native
            }));
        }
        observation.used = true;
        let (after_reading, after_rows) = Reading::read()?;
        if after_reading.world != observation.world {
            return Ok(json!({
                "ok": false, "applied": false, "read_only": false,
                "submitted": true, "confirmed": false, "retry_safe": false,
                "error": "新增请求已提交，但世界在读回期间发生变化，请重新读取居民名单"
            }));
        }
        let before_set = observation.ids.clone();
        let after_ids = after_rows.iter().map(identity).collect::<BTreeSet<_>>();
        let (added, left, one) = difference(&before_set, &after_ids);
        if added != 1 || left != 0 || one.is_none() {
            return Ok(json!({
                "ok": false, "applied": false, "read_only": false,
                "submitted": true, "confirmed": false, "retry_safe": false,
                "before": before_rows.len(), "after": after_rows.len(),
                "added": added, "left": left,
                "error": "新增请求已提交，但未能唯一确认新增居民，禁止自动重试"
            }));
        }
        let person = after_rows
            .iter()
            .find(|row| identity(row) == one.clone().unwrap())
            .ok_or("无法读回新增居民")?;
        let details = crate::read_dwarf_skills(person.address.clone());
        let skills = crate::resident_plan::verified(&details, person, after_reading.pid, "skills")?;
        let skill_rows = compare_skills(&candidate, skills)?;
        let skills_ok = skill_rows.iter().all(|row| row["matched"] == true);
        let name_ok = candidate["name"] == person.native_name;
        let gender_ok = candidate["gender"] == person.gender;
        if !skills_ok || !name_ok || !gender_ok {
            return Ok(json!({
                "ok": false, "applied": false, "read_only": false,
                "submitted": true, "confirmed": false, "retry_safe": false,
                "member": {"name":person.native_name,"gender":person.gender,"name_ok":name_ok,"gender_ok":gender_ok,"skills":skill_rows},
                "error": "新增居民已出现，但姓名、性别或技能读回与方案不一致"
            }));
        }
        Ok(json!({
            "ok": true, "applied": true, "read_only": false,
            "confirmed": true, "submitted": true, "retry_safe": false,
            "before": before_rows.len(), "after": after_rows.len(),
            "added": 1, "left": 0, "member": {"name":person.native_name,"gender":person.gender,"name_ok":true,"gender_ok":true,"skills":skill_rows},
            "native": native
        }))
    };
    run().unwrap_or_else(|error| {
        json!({"ok":false,"applied":false,"read_only":false,"confirmed":false,"retry_safe":false,"error":error})
    })
}

fn difference(a: &BTreeSet<String>, b: &BTreeSet<String>) -> (usize, usize, Option<String>) {
    let added = b.difference(a).collect::<Vec<_>>();
    let left = a.difference(b).count();
    (
        added.len(),
        left,
        if added.len() == 1 && left == 0 {
            Some(added[0].clone())
        } else {
            None
        },
    )
}

fn compare_skills(wanted: &Value, observed: &[Value]) -> Result<Vec<Value>> {
    let mut entries = std::collections::BTreeMap::new();
    for row in observed {
        let id = row["id"].as_str().ok_or("技能标识缺失")?;
        let n = row["value"]
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or("技能值缺失")?;
        if entries.insert(id, n).is_some() {
            return Err("个人技能重复".into());
        }
    }
    let mut out = Vec::new();
    for s in wanted["skills"].as_array().ok_or("方案缺少技能表")? {
        let id = s["id"].as_str().ok_or("技能标识缺失")?;
        let expected = s["value"].as_f64().ok_or("目标技能值缺失")?;
        let actual = entries.get(id).copied();
        out.push(json!({"id":id,"target":expected,"actual":actual,"matched":actual.is_some_and(|n|(n-expected).abs()<=0.05)}));
    }
    Ok(out)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn compare_arrival(token: String) -> Value {
    let run = || -> Result<Value> {
        let mut lock = PREVIOUS.lock().map_err(|_| "观察记录不可读")?;
        let a = lock
            .as_ref()
            .filter(|a| a.token == token)
            .ok_or("方案已失效，请重新核对")?;
        let (r, rows) = Reading::read()?;
        if a.world != r.world || r.skipped != 0 {
            *lock = None;
            return Err("世界已切换或居民名单不完整，已清除观察记录".into());
        }
        let ids = rows.iter().map(identity).collect::<BTreeSet<_>>();
        if ids.len() != rows.len() {
            return Err("名单中有重复身份".into());
        }
        let (added, left, one) = difference(&a.ids, &ids);
        let mut result = json!({"ok":true,"applied":false,"read_only":true,"pid":r.pid,"added":added,"left":left,
            "count":rows.len(),"token":token,"member":null});
        if let Some(id) = one {
            let person = rows
                .iter()
                .find(|d| identity(d) == id)
                .ok_or("无法核对新增居民")?;
            let details = crate::read_dwarf_skills(person.address.clone());
            let skills = crate::resident_plan::verified(&details, person, r.pid, "skills")?;
            let fields = compare_skills(&a.candidate, skills)?;
            if Reading::read()?.0.signature != r.signature {
                return Err("读取技能时居民名单已变化".into());
            }
            result["member"] = json!({"name":person.native_name,"gender":person.gender,
                "name_ok":a.candidate["name"]==person.native_name,
                "gender_ok":a.candidate["gender"]==person.gender,"skills":fields});
        }
        Ok(result)
    };
    run().unwrap_or_else(fail)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn name_pool_boundaries_limit_and_non_unique_arrivals() {
        let name =
            |index| serde_json::from_value(json!({"gender":"female","index":index})).unwrap();
        let skill =
            || serde_json::from_value(json!({"id":crate::PSK_ORDER[0],"value":10.})).unwrap();
        let v = candidate(name(108), vec![skill()]).unwrap();
        assert_eq!(v["gender"], "女");
        assert!(candidate(name(109), vec![]).is_err());
        assert!(candidate(name(0), vec![skill(), skill()]).is_err());
        let found = compare_skills(&v, &[json!({"id":crate::PSK_ORDER[0],"value":10.01})]).unwrap();
        assert_eq!(found[0]["matched"], true);
        assert_eq!(compare_skills(&v, &[]).unwrap()[0]["matched"], false);
        let a = BTreeSet::from(["1".into(), "2".into()]);
        let mut b = a.clone();
        assert_eq!(difference(&a, &b), (0, 0, None));
        b.insert("3".into());
        assert_eq!(difference(&a, &b), (1, 0, Some("3".into())));
        b.remove("1");
        assert_eq!(difference(&a, &b), (1, 1, None));
    }
}
