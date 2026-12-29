//! Read-only observations for the original local Imp pickup path (Steam 27594712).
//! Never send cargo, choose a trade destination or change stock here.
use super::*;
use ctw_memory::MemorySource;

fn member(p: &LiveProcess, actor: u32) -> Option<bool> {
    // Imp::OnFirstUpdate registers local collectors here. The trade list is separate.
    let head = p.base.checked_add(0xe9a860)?;
    let first = read_u32(p, head)?;
    let last = read_u32(p, head + 4)?;
    let len = last.checked_sub(first)?;
    if len == 0 {
        return Some(false);
    }
    if len > 4096 || len % 4 != 0 || !ctw_game::valid_runtime_pointer(first as i32) {
        return None;
    }
    let items = p.read(first, len as usize).ok()?;
    if items.len() != len as usize
        || read_u32(p, head) != Some(first)
        || read_u32(p, head + 4) != Some(last)
    {
        return None;
    }
    Some(
        items
            .chunks_exact(4)
            .filter(|v| *v == actor.to_le_bytes())
            .count()
            == 1,
    )
}

fn state(dest: i32, resource: i32, remaining: i32, paired: bool) -> &'static str {
    if dest != 0 {
        "trade"
    } else if resource >= 0 {
        "carrying"
    } else if resource != -1 || remaining < -1 {
        "unknown"
    } else if remaining == 0 {
        "finished"
    } else if paired {
        "assigned"
    } else {
        "idle"
    }
}

fn ground(p: &LiveProcess, root: u32, w: i32, h: i32) -> Option<Vec<[i32; 3]>> {
    let rows = crate::magic_collect::receipt::drops(p, p.base, root)?;
    let mut choices = BTreeMap::new();
    for (obj, id) in rows {
        if id > 65535 || obj > u32::MAX - 0x180 {
            continue;
        }
        // Exclude occupied/reserved and non-pickup entities. AI and pathfinding
        // still have the final say. No claim that the closest job will be assigned.
        if read_u32(p, obj + 0x128) != Some(0)
            || read_u32(p, obj + 0x150)? & 255 == 0
            || read_u32(p, obj + 0x121)? & 255 == 0
        {
            continue;
        }
        let t = read_u32(p, obj + 0x28)?;
        if !ctw_game::valid_runtime_pointer(t as i32)
            || t > u32::MAX - 0x30
            || read_u32(p, t + 4) != Some(obj)
        {
            continue;
        }
        let x = read_i32(p, t + 0x24)?;
        let y = read_i32(p, t + 0x28)?;
        if (0..w).contains(&x) && (0..h).contains(&y) && read_u32(p, obj + 0x17c) == Some(id) {
            *choices.entry((x, y)).or_insert(0) += 1;
        }
    }
    Some(choices.into_iter().map(|((x, y), n)| [x, y, n]).collect())
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn read_imp_hauling(
    pid: u32,
    world_session: String,
    serial: Option<u32>,
    previous: Option<i32>,
) -> Value {
    let run = || -> Result<Value, String> {
        let mut p = attach()?;
        let owner = read_pet_session(&mut p)?;
        if owner.pid != pid
            || owner.world_session != world_session
            || p.read_only_build() != Some(STEAM_27594712)
        {
            return Err("世界或版本已变化，请重新打开。".into());
        }
        let base = p.base;
        let (_, root, w, h, ..) = crate::map_dimensions(&mut p, base)?;
        let mut message =
            json!({"ok":true,"pid":pid,"world_session":world_session,"serial":serial});
        if let Some(serial) = serial {
            let rows = snapshot(&mut p)?;
            let mut found = rows.iter().filter(|v| v.serial == Some(serial));
            let a = found
                .next()
                .filter(|v| {
                    v.identified() && v.species == Some("imp_cargo") && found.next().is_none()
                })
                .ok_or("未找到这只搬运小精灵，请刷新名单。")?;
            let obj = a.object;
            if obj > u32::MAX - 0x810 {
                return Err("个体资料无效".into());
            }
            let pos = a.pos.unwrap();
            let registered = member(&p, obj);
            message["local"] = json!(registered);
            message["col"] = json!(pos.col);
            message["row"] = json!(pos.row);
            if registered == Some(true) {
                let get = |offset| read_i32(&p, obj + offset).ok_or("搬运状态暂不可读");
                let resource = get(0x7d0)?;
                let dest = get(0x7e0)?;
                let state = state(dest, resource, get(0x7f8)?, get(0x7e4)? != 0);
                message["state"] = json!(state);
                if dest == 0 {
                    let id = if resource >= 0 {
                        Some(resource)
                    } else {
                        previous
                    };
                    if let Some(id) = id.filter(|v| (0..65536).contains(v)) {
                        if let Ok(items) = Game::new(&mut p, base).read_items(None) {
                            if let Some(item) = items.iter().find(|v| v.index == id) {
                                if read_i32(&p, obj + 0x7d0) == Some(resource) {
                                    let names = crate::item_display_names(&crate::read_config());
                                    let title = names
                                        .get(&item.name_en.to_lowercase())
                                        .filter(|s| !s.is_empty())
                                        .unwrap_or(&item.name_en);
                                    message["item"] = json!({"id":id,"name":title,"qty":item.qty,"loaded":resource==id});
                                }
                            }
                        }
                    }
                }
                if lifecycle::serial_for(&p, obj, root) != Some(serial)
                    || member(&p, obj) != Some(true)
                {
                    return Err("个体状态变化，请重新观察。".into());
                }
            }
        } else {
            message["drops"] = json!(ground(&p, root, w, h).ok_or("掉落物正在变化，请稍后重试。")?);
        }
        world(&mut p, &owner)?;
        Ok(message)
    };
    run().unwrap_or_else(|e| json!({"ok":false,"error":e}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normal_pickup_is_not_a_trade() {
        assert_eq!(state(0, -1, -1, false), "idle");
        assert_eq!(state(0, -1, -1, true), "assigned");
        assert_eq!(state(0, 0, -1, true), "carrying");
        assert_eq!(state(0, -1, 0, false), "finished");
        assert_eq!(state(0, -2, 5, false), "unknown");
        for d in [1, 2] {
            assert_eq!(state(d, 8, -1, true), "trade")
        }
    }
    #[test]
    #[ignore = "read-only inspection of current drops"]
    fn local_only() {
        let mut p = attach().unwrap();
        let s = read_pet_session(&mut p).unwrap();
        let r = read_imp_hauling(s.pid, s.world_session, None, None);
        assert_eq!(r["ok"], true, "{}", r["error"]);
        println!("GROUND_ONLY {}", r["drops"]);
    }
}
