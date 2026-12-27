use super::*;
use crate::{
    map_dimensions, map_source_unchanged, read_time_from, runtime_checks, world_activity, GAME_EXE,
};
use ctw_memory::LiveProcess;

/// The scene reader is intentionally narrower than the general read layout.
/// A recognized image is not enough to reuse every old observation path.
/// Keep this table close to the dispatch so a new scene cannot silently
/// inherit an unverified layout.
fn supports_read_only_scene(build: Option<u32>, kind: Scene) -> bool {
    match build {
        Some(ctw_memory::STEAM_27408575) => true,
        // Both comparisons use the current version's existing world readers.
        Some(ctw_memory::STEAM_27594712) => matches!(kind, Scene::Waves | Scene::Quests),
        Some(ctw_memory::STEAM_27501645) => matches!(
            kind,
            Scene::Doors | Scene::Collect | Scene::Waves | Scene::Creatures
        ),
        _ => false,
    }
}

fn unsupported_scene_message(kind: Scene) -> &'static str {
    match kind {
        Scene::Quests => "新版任务场景仍依赖未核实的世界事件字段入口",
        Scene::Pets => "新版宠物场景的对象字段尚未完成逐字段核对",
        Scene::Pandora => "新版潘多拉场景的对象入口尚未完成逐字段核对",
        Scene::Entities => "新版特殊对象场景的对象数组尚未完成逐字段核对",
        Scene::Doors | Scene::Collect | Scene::Waves | Scene::Creatures => {
            "当前场景暂不支持此游戏版本"
        }
    }
}

fn open(kind: Option<Scene>) -> Result<LiveProcess> {
    let process = LiveProcess::attach(GAME_EXE).map_err(|_| "请先进入一个存档世界")?;
    if let Some(kind) = kind {
        if !supports_read_only_scene(process.read_only_build(), kind) {
            return Err(unsupported_scene_message(kind).into());
        }
    } else if !matches!(
        process.read_only_build(),
        Some(ctw_memory::STEAM_27408575 | ctw_memory::STEAM_27501645 | ctw_memory::STEAM_27594712)
    ) {
        return Err("场景观察需要已适配的只读版本".into());
    }
    Ok(process)
}

fn fingerprint(pid: u32, dims: crate::MapDimensions) -> String {
    digest(json!([pid, dims]).to_string().as_bytes())
}
pub(super) fn identity() -> Result<(u32, String)> {
    let mut p = open(None)?;
    let base = p.base;
    let dims = map_dimensions(&mut p, base)?;
    Ok((p.pid, fingerprint(p.pid, dims)))
}

fn check<'a>(raw: &'a Value, pid: u32, list: &str) -> Result<&'a [Value]> {
    if raw["ok"] != true || raw["pid"] != pid {
        return Err(raw["error"]
            .as_str()
            .unwrap_or("场景识别失败或来源变化")
            .into());
    }
    raw[list]
        .as_array()
        .map(Vec::as_slice)
        .ok_or("场景列表不完整".into())
}

fn quests(f: &mut Frame, p: &mut LiveProcess, dims: crate::MapDimensions) -> Result<Value> {
    let log = crate::live_quests::get_live_quest_log();
    if log["pid"] != f.pid || log["signature"] != f.signature || log["ok"] != true {
        return Err(log["error"]
            .as_str()
            .unwrap_or("任务观察与本局来源不一致")
            .into());
    }
    let rows = log["journal"]["rows"].as_array().ok_or("任务表不可读")?;
    let mut summary = Vec::new();
    let mut rewards = BTreeSet::new();
    for r in rows {
        let id = r["id"].as_str().ok_or("任务标识缺失")?;
        let title = r["title"].as_str().unwrap_or(id);
        let state = json!({"listed":r["listed"],"position":r["position"],"done":r["marked_done"],"read":r["marked_read"],
            "pending":r["pending_position"],"requirements":r["requirements"],"research":r["research"]});
        f.row(format!("quest:{id}"), title.into(), state)?;
        for reward in r["rewards"].as_array().into_iter().flatten() {
            if let Some(id) = reward["id"].as_str() {
                rewards.insert(id.to_ascii_lowercase());
            }
        }
        summary.push(json!({"title":title,"id":id,"position":r["position"],"done":r["marked_done"],"read":r["marked_read"],
            "pending":r["pending_position"],"research":r["research"]["status"],"progress":r["progress"],
            "rewards":r["rewards"],"xp":r["experience"]}));
    }
    let base = p.base;
    let (fields, source) = world_activity::fields::capture(p, base)?;
    if source != dims {
        return Err("世界事件与任务来源不同".into());
    }
    for (key, value) in &fields {
        f.row(format!("field:{key}"), key.to_owned(), json!(value))?;
    }
    let weather = crate::get_environment_state();
    let weather = &weather["weather"];
    f.row(
        "weather".into(),
        "天气".into(),
        json!({"precipitation":weather["precipitation"],"lightning":weather["lightning_state"]}),
    )?;
    let mut observed = 0;
    if let Ok(items) = inventory(p) {
        for (id, title, n) in items {
            if rewards.contains(&id) {
                observed += 1;
                f.row(format!("reward:{id}"), title, json!(n))?;
            }
        }
    }
    let image = p.image_path();
    let basics = runtime_checks::read_basics_from(p, base, p.pid, image.as_deref());
    f.row("xp".into(), "累计经验".into(), json!(basics.xp))?;
    Ok(
        json!({"rows":summary,"evidence":log["journal"]["evidence"],"weather":weather["state"],
        "fields":fields.len(),"rewards":observed,"reward_claimed":null,"xp":basics.xp}),
    )
}

fn pets(f: &mut Frame) -> Result<Value> {
    let raw = crate::pets::get_pet_houses();
    let mut pets = Vec::new();
    for v in check(&raw, f.pid, "pets")? {
        let key = v["address"].as_str().ok_or("宠物身份缺失")?;
        let title = v["pet_type"].as_str().unwrap_or("unknown");
        let hp = if v["hp_state"] == "verified" {
            v["hp"].as_f64()
        } else {
            None
        };
        let max = if hp.is_some() {
            v["hp_max"].as_f64()
        } else {
            None
        };
        let summary = json!({"kind":title,"hp":hp,"max":max,"x":v["x"],"y":v["y"]});
        f.row(
            format!("pet:{}", digest(key.as_bytes())),
            title.into(),
            summary.clone(),
        )?;
        pets.push(summary);
    }
    let mut houses = Vec::new();
    for v in check(&raw, f.pid, "houses")? {
        let key = v["address"].as_str().ok_or("宠物屋身份缺失")?;
        let summary = json!({"kind":v["pet_type"],"state":v["state"],"x":v["x"],"y":v["y"]});
        f.row(
            format!("house:{}", digest(key.as_bytes())),
            "宠物屋".into(),
            summary.clone(),
        )?;
        houses.push(summary);
    }
    if raw["pet_count"] != pets.len() || raw["house_count"] != houses.len() {
        return Err("宠物或宠物屋数量不符".into());
    }
    Ok(json!({"pets":pets,"houses":houses,"types":crate::pets::PET_TYPES,"limit":null}))
}

fn inventory(p: &mut LiveProcess) -> Result<Vec<(String, String, i32)>> {
    let image = p.image_path();
    let base = p.base;
    let items = ctw_game::Game::new(p, base).read_items(image.as_deref())?;
    let display_names = crate::item_display_names(&crate::read_config());
    let mut out = Vec::new();
    let mut names = BTreeSet::new();
    for row in items {
        let id = row.name_en.to_ascii_lowercase();
        if row.qty < 0 || !names.insert(id.clone()) {
            return Err("库存数量无效或物品标识重复".into());
        }
        let title = display_names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| id.clone());
        out.push((id, title, row.qty));
    }
    Ok(out)
}

fn magic(p: &mut LiveProcess, id: &str) -> Result<Value> {
    let base = p.base;
    let items = ctw_game::Game::new(p, base).scan_magic_items()?;
    let mut list = items.iter().filter(|i| i.id == id);
    let item = list.next().ok_or("未读取到对应法术参数")?;
    if list.next().is_some() {
        return Err("法术来源不唯一".into());
    }
    let mut values = BTreeMap::new();
    for param in &item.fields {
        if matches!(param.name, "use_mana" | "radius" | "time")
            && param.kind == "int"
            && param.value.fract() == 0.
            && (0.0..=1e8).contains(&param.value)
        {
            if values.insert(param.name, param.value as u64).is_some() {
                return Err("法术属性重复".into());
            }
        }
    }
    Ok(json!(values))
}

fn doors(f: &mut Frame, p: &mut LiveProcess) -> Result<Value> {
    let raw = crate::portal_objects::get_portals();
    let mut rows = Vec::new();
    for v in check(&raw, f.pid, "portals")? {
        let key = v["object"].as_u64().ok_or("魔法门标识缺失")?;
        let timer = v["timer"]
            .as_f64()
            .filter(|s| *s > 0.)
            .ok_or("魔法门计时无效")?;
        let row = json!({"timer":timer,"locked":v["locked"]});
        f.row(
            format!("door:{}", digest(&key.to_le_bytes())),
            format!("普通门 #{}", rows.len() + 1),
            row.clone(),
        )?;
        rows.push(row);
    }
    let spell = magic(p, "magic_portal");
    Ok(json!({"doors":rows,"magic":spell.as_ref().ok(),"error":spell.as_ref().err()}))
}

fn collect(f: &mut Frame, p: &mut LiveProcess, dims: crate::MapDimensions) -> Result<Value> {
    let base = p.base;
    let image = p.image_path();
    let basic = runtime_checks::read_basics_from(p, base, p.pid, image.as_deref());
    let spell = magic(p, "magic_collect")?;
    let stock = inventory(p)?;
    let size = stock.len();
    for (id, name, n) in stock {
        f.row(format!("stock:{id}"), name, json!(n))?
    }
    f.row("mana".into(), "法力".into(), json!(basic.mana_current))?;
    f.row("magic".into(), "收集魔法".into(), spell.clone())?;
    f.layers = Some(runtime_checks::read_layers(p, base, dims)?);
    Ok(json!({"mana":basic.mana_current,"magic":spell,"items":size,"observed_drops":null}))
}

fn pandora(f: &mut Frame, p: &mut LiveProcess) -> Result<Value> {
    let raw = crate::read_pandora_status(p);
    let events = crate::get_pandora_events();
    let rows = events["events"].as_array().ok_or("事件目录无效")?;
    let ready = raw["ok"] == true && raw["read_only"] == true && raw["pid"] == p.pid;
    let status = if ready {
        json!({"seconds":raw["countdown_seconds"],"chests":raw["chest_count"],
        "generator":raw["spawner"].as_str().map(|s|digest(s.as_bytes()))})
    } else {
        json!({"reason":raw["reason"].as_str().or(raw["error"].as_str()).unwrap_or("生成器未确认")})
    };
    f.row("pandora".into(), "潘多拉生成器".into(), status.clone())?;
    Ok(json!({"status":status,"events":rows,"available":ready}))
}

fn waves(f: &mut Frame, p: &mut LiveProcess, dims: crate::MapDimensions) -> Result<Value> {
    let base = p.base;
    let state = crate::read_waves_from(p, base)?;
    let time = read_time_from(p);
    let night = time
        .bounds
        .as_ref()
        .zip(time.current)
        .filter(|_| time.ok && time.pid == Some(p.pid))
        .map(|(b, n)| (b.night_begin..b.night_end).contains(&n));
    let mut data = json!({"night":night,"period":time.phase});
    for key in [
        "enabled",
        "state",
        "phase",
        "countdown",
        "portal_count",
        "wave_count",
        "spawn_tasks",
        "sites",
        "counters",
    ] {
        data[key] = state[key].clone();
    }
    f.row("phase".into(), "红门阶段".into(), data.clone())?;
    f.layers = Some(runtime_checks::read_layers(p, base, dims)?);
    Ok(data)
}

fn entities(f: &mut Frame, p: &mut LiveProcess, dims: crate::MapDimensions) -> Result<Value> {
    let scan = crate::world_objects::scan_from(p, dims, Some(false), true)?;
    let all = crate::world_objects::complete_scan(&scan, f.pid, &f.signature)
        .ok_or("对象记录不完整，请重新读取")?;
    let mut counts = BTreeMap::new();
    for v in all {
        let id = v["id"].as_str().ok_or("对象类型缺失")?;
        let key = v["address"].as_str().ok_or("对象标识缺失")?;
        let (x, y) = (
            v["col"].as_u64().ok_or("对象位置错误")?,
            v["row"].as_u64().ok_or("对象位置错误")?,
        );
        if x >= f.width as u64 || y >= f.height as u64 {
            return Err("对象坐标越界".into());
        }
        *counts.entry(id).or_insert(0usize) += 1;
        f.row(
            digest(key.as_bytes()),
            crate::save_structures::title(id),
            json!({"id":id,"col":x,"row":y}),
        )?;
    }
    let base = p.base;
    f.layers = Some(runtime_checks::read_layers(p, base, dims)?);
    let mut types = crate::object_layout::catalog();
    for t in &mut types {
        t["existing"] = json!(counts
            .get(t["id"].as_str().unwrap_or(""))
            .copied()
            .unwrap_or_default());
    }
    Ok(json!({"types":types,"existing":all.len()}))
}

pub(super) fn read(kind: Scene) -> Result<Frame> {
    let mut p = open(Some(kind))?;
    let (base, pid) = (p.base, p.pid);
    let dims = map_dimensions(&mut p, base)?;
    let (data, _, w, h, x, y) = dims;
    let mut f = Frame {
        pid,
        world: fingerprint(pid, dims),
        signature: crate::map_signature(data, w, h, x, y),
        width: w as usize,
        height: h as usize,
        ..Default::default()
    };
    f.data = match kind {
        Scene::Quests => quests(&mut f, &mut p, dims)?,
        Scene::Pets => pets(&mut f)?,
        Scene::Doors => doors(&mut f, &mut p)?,
        Scene::Collect => collect(&mut f, &mut p, dims)?,
        Scene::Pandora => pandora(&mut f, &mut p)?,
        Scene::Waves => waves(&mut f, &mut p, dims)?,
        Scene::Creatures => creatures::read(&mut f, &crate::get_creature_list())?,
        Scene::Entities => entities(&mut f, &mut p, dims)?,
    };
    if !map_source_unchanged(&mut p, base, dims) {
        return Err("场景读取期间世界发生变化".into());
    }
    Ok(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_build_matrix_keeps_unverified_new_paths_closed() {
        let all = [
            Scene::Quests,
            Scene::Pets,
            Scene::Doors,
            Scene::Collect,
            Scene::Pandora,
            Scene::Waves,
            Scene::Creatures,
            Scene::Entities,
        ];
        for kind in all {
            assert_eq!(
                supports_read_only_scene(Some(ctw_memory::STEAM_27594712), kind),
                matches!(kind, Scene::Waves | Scene::Quests)
            );
            assert!(supports_read_only_scene(
                Some(ctw_memory::STEAM_27408575),
                kind
            ));
        }
        for kind in [Scene::Doors, Scene::Collect, Scene::Waves, Scene::Creatures] {
            assert!(supports_read_only_scene(
                Some(ctw_memory::STEAM_27501645),
                kind
            ));
        }
        for kind in [Scene::Quests, Scene::Pets, Scene::Pandora, Scene::Entities] {
            assert!(!supports_read_only_scene(
                Some(ctw_memory::STEAM_27501645),
                kind
            ));
        }
        assert!(!supports_read_only_scene(Some(1), Scene::Waves));
        assert!(!supports_read_only_scene(None, Scene::Creatures));
    }
}
