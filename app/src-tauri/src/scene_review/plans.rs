use super::*;

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Drop {
    pub(super) id: String,
    pub(super) col: usize,
    pub(super) row: usize,
    pub(super) quantity: u32,
}

fn rows<'a>(f: &'a Frame, key: &str) -> Result<&'a [Value]> {
    f.data[key]
        .as_array()
        .map(Vec::as_slice)
        .ok_or_else(|| format!("缺少场景列表 · {key}"))
}
fn heal(f: &Frame, index: Option<usize>, percent: f64) -> Result<Value> {
    let pets = rows(f, "pets")?;
    if pets.is_empty()
        || index.is_some_and(|i| i >= pets.len())
        || !(0.0..=100.).contains(&percent)
        || percent == 0.
    {
        return Err("请选择活动宠物，恢复比例须大于 0 且不超过 100%".into());
    }
    let mut changes = Vec::new();
    let mut skipped = Vec::new();
    let mut selected = 0;
    for (i, row) in pets.iter().enumerate() {
        if index.is_some_and(|v| v != i) {
            continue;
        }
        selected += 1;
        match (row["hp"].as_f64(), row["max"].as_f64()) {
            (Some(hp), Some(max)) if hp > 0. && hp <= max && max.is_finite() => {
                let after = hp.max(max * percent / 100.);
                if after > hp {
                    changes.push(
                        json!({"index":i,"kind":row["kind"],"before":hp,"after":after,"max":max}),
                    )
                }
            }
            _ => skipped.push(i),
        }
    }
    Ok(
        json!({"selected":selected,"unselected":pets.len()-selected,"skipped":skipped,"changes":changes,
        "unchanged":selected-skipped.len()-changes.len()}),
    )
}

fn pets(
    f: &Frame,
    species: &str,
    count: u32,
    house: Option<usize>,
    limit: Option<u32>,
    automatic: bool,
) -> Result<Value> {
    let before = rows(f, "pets")?.len();
    let houses = rows(f, "houses")?;
    if !crate::pets::PET_TYPES.contains(&species)
        || !(1..=20).contains(&count)
        || limit.is_some_and(|n| !(1..=999).contains(&n))
    {
        return Err("物种须来自目录，一批 1 至 20 只，目标上限 1 至 999".into());
    }
    if let Some(i) = house {
        let row = houses.get(i).ok_or("所选宠物屋不在本次名单内")?;
        if row["kind"] != species || row["state"] != "empty" || count != 1 {
            return Err("按屋试算仅接受同种、空闲且尚未生成的单间宠物屋".into());
        }
    }
    let allowed = limit
        .map(|n| (n as usize).saturating_sub(before).min(count as usize))
        .unwrap_or(count as usize);
    let after = before + allowed;
    // A single house is not reusable in the next simulated batch.
    let next_batch = if !automatic {
        None
    } else if house.is_some() {
        Some(0)
    } else {
        limit.map(|n| (n as usize).saturating_sub(after).min(count as usize))
    };
    Ok(
        json!({"before":before,"after":after,"requested":count,"omitted":count as usize-allowed,
        "species":species,"house":house,"limit":limit,"actual_limit":f.data["limit"],
        "automatic":automatic,"remaining":limit.map(|n|(n as usize).saturating_sub(after)),
        "next_batch":next_batch}),
    )
}

fn door(f: &Frame, index: usize, op: &str, seconds: f64, elapsed: f64) -> Result<Value> {
    let entries = rows(f, "doors")?;
    let selected = entries.get(index).ok_or("请先选择活动普通门")?;
    let before = selected["timer"]
        .as_f64()
        .filter(|v| *v > 0.01)
        .ok_or("魔法门计时已失效")?;
    if !seconds.is_finite() || !(0.0..=604800.).contains(&elapsed) {
        return Err("无效的计时参数".into());
    }
    let (target, locked) = match op {
        "close" => (0., false),
        "lock" => (before, true),
        "resume" => (before, false),
        "set" if seconds >= 1. => (seconds, false),
        "add" if seconds > 0. && before + seconds >= 1. => (before + seconds, false),
        _ => return Err("请选择设定、延时、锁定、继续或关闭，设定后须至少 1 秒".into()),
    };
    if !target.is_finite() || target > f32::MAX as f64 {
        return Err("门的计时超出范围".into());
    }
    let projected = if locked {
        target
    } else {
        (target - elapsed).max(0.)
    };
    Ok(
        json!({"index":index,"before":before,"target":target,"elapsed":elapsed,"locked":locked,
        "projected":projected,"preserved":entries.len()-1,"closed":projected==0.,"restore":before}),
    )
}

fn duration(f: &Frame, multiplier: f64) -> Result<Value> {
    let base = f.data["magic"]["time"]
        .as_u64()
        .filter(|v| *v > 0)
        .ok_or("本局普通魔法门时长未确认")?;
    if !(0.01..=1000.).contains(&multiplier) {
        return Err("时长倍率需在 0.01 至 1000 之间".into());
    }
    Ok(
        json!({"original":base,"target":base as f64*multiplier,"multiplier":multiplier,"restore":base,
        "preserved":rows(f,"doors")?.len()}),
    )
}

fn cell(f: &Frame, x: usize, y: usize) -> Result<(bool, i64)> {
    let grid = f.layers.as_ref().ok_or("缺少本世界地形")?;
    if x >= f.width || y >= f.height {
        return Err(format!("落点 ({x}, {y}) 越界"));
    }
    let i = y * f.width + x;
    let (Some(&front), Some(&inside), Some(&flags), Some(&water)) = (
        grid.front.get(i),
        grid.w2.get(i),
        grid.bg.get(i),
        grid.water.get(i),
    ) else {
        return Err("格子信息不完整".into());
    };
    Ok((
        front == 65535 && inside == 65535 && flags & 0x10002 == 0,
        water & 31,
    ))
}

fn center(f: &Frame) -> Result<[usize; 2]> {
    // Match the centre-out square perimeter order of the single target picker.
    let (x, y) = ((f.width - 1) / 2, (f.height - 1) / 2);
    if cell(f, x, y)?.0 {
        return Ok([x, y]);
    }
    for r in 1..f.width.max(f.height) {
        let (left, right, top, bottom) = (
            x.saturating_sub(r),
            (x + r).min(f.width - 1),
            y.saturating_sub(r),
            (y + r).min(f.height - 1),
        );
        for col in left..=right {
            for row in [top, bottom] {
                if cell(f, col, row)?.0 {
                    return Ok([col, row]);
                }
            }
        }
        for row in top + 1..bottom {
            for col in [left, right] {
                if cell(f, col, row)?.0 {
                    return Ok([col, row]);
                }
            }
        }
    }
    Err("本图没有找到空落点".into())
}

fn collect(f: &Frame, point: Option<[usize; 2]>, drops: &[Drop]) -> Result<Value> {
    let (w, h) = (f.width, f.height);
    if w == 0 || h == 0 || w > 1000 || h > 1000 || w * h > 200000 || drops.len() > 4096 {
        return Err("地图尺寸或候选掉落物数量无效".into());
    }
    let [x, y] = match point {
        Some(v) => v,
        None => center(f)?,
    };
    let (empty, water) = cell(f, x, y)?;
    let cost = f.data["magic"]["use_mana"]
        .as_u64()
        .ok_or("收集法力消耗未确认")?;
    let normal = f.data["magic"]["radius"]
        .as_u64()
        .filter(|v| *v > 0 && *v <= 512)
        .ok_or("收集半径未确认")?;
    let radius = if point.is_none() {
        (((w - 1 - x).max(x) as f64)
            .hypot((h - 1 - y).max(y) as f64)
            .ceil() as usize)
            + 2
    } else {
        normal as usize
    };
    let full = point.is_none();
    let mana = if full { 0 } else { cost };
    let inside =
        |c: usize, r: usize| c.abs_diff(x).pow(2) + r.abs_diff(y).pow(2) <= radius * radius;
    let cells = (0..h)
        .map(|r| (0..w).filter(|&c| inside(c, r)).count())
        .sum::<usize>();
    let mut totals = BTreeMap::<String, u64>::new();
    let mut outside = 0;
    for d in drops {
        if d.col >= w
            || d.row >= h
            || d.quantity == 0
            || d.quantity > 1_000_000
            || d.id.len() > 128
            || !f.rows.contains_key(&format!("stock:{}", d.id))
        {
            return Err("候选掉落物 ID、数量或格坐标无效".into());
        }
        if inside(d.col, d.row) {
            *totals.entry(d.id.clone()).or_default() += u64::from(d.quantity)
        } else {
            outside += 1
        }
    }
    let mut stock = Vec::new();
    for (id, n) in totals {
        let (title, q) = &f.rows[&format!("stock:{id}")];
        let before = q.as_u64().ok_or("库存数量不可读")?;
        let after = before
            .checked_add(n)
            .filter(|&v| v <= i32::MAX as u64)
            .ok_or("预计入库后数量越界")?;
        stock.push(json!({"id":id,"name":title,"before":before,"amount":n,"after":after}));
    }
    let available = f.data["mana"].as_f64();
    let in_range = radius <= crate::magic_collect::MAX_FULL_MAP_RADIUS as usize;
    Ok(
        json!({"col":x,"row":y,"radius":radius,"covered":cells,"total":w*h,"water":water,"empty":empty,"full":full,
        "in_range":in_range,"mana":available,"cost":mana,"normal_cost":cost,"enough":available.map(|v|v>=mana as f64),
        "inside":drops.len()-outside,"outside":outside,"stock":stock,"observed_drops":null}),
    )
}

fn pandora(f: &Frame, key: Option<String>, seconds: f64) -> Result<Value> {
    if !(0.1..=604800.).contains(&seconds) {
        return Err("潘多拉计时需在 0.1 至 604800 秒之间".into());
    }
    let status = &f.data["status"];
    let ready = f.data["available"] == true
        && status["chests"] == 0
        && status["seconds"].as_f64().is_some_and(|s| s > 0.);
    let mut out = json!({"timer_verified":ready,"before":status["seconds"],"target":seconds,"random":key.is_none(),
        "queue_consumed":false,"observed_event":null});
    if let Some(key) = key {
        let event = rows(f, "events")?
            .iter()
            .find(|v| v["key"] == key)
            .ok_or("事件不在本次目录内")?;
        let plan = crate::pandora_queue::rehearse_pandora_events(Some(key), None);
        if plan["ok"] != true || plan["verified_rollback"] != true {
            return Err(plan["error"].as_str().unwrap_or("事件演练未通过").into());
        }
        out["event"] = event.clone();
        out["restored"] = json!(true);
        out["source"] = plan["source"].clone();
    }
    Ok(out)
}

fn wave(f: &Frame, op: &str, seconds: f64) -> Result<Value> {
    if f.data["enabled"] != 1 || !f.data["phase"].is_string() {
        return Err("红门未启用或阶段未识别".into());
    }
    let before = f.data["countdown"]
        .as_f64()
        .filter(|v| *v >= 0.)
        .ok_or("波次倒计时未确认")?;
    let stage = f.data["state"].as_u64().ok_or("未知红门阶段")?;
    let end = op == "end";
    let target = match op {
        "end" if stage == 0 => return Err("本局正在等待下一波，没有可结束的进行中事件".into()),
        "end" if (1..=3).contains(&stage) => None,
        "add" if seconds > 0. => Some(before + seconds),
        "set" if seconds >= 0. => Some(seconds),
        "lock" if before > 0. => Some(before),
        "resume" => Some(before),
        _ => return Err("不支持该波次操作或当前阶段不适用".into()),
    };
    if target.is_some_and(|s| !(0.0..=604800.).contains(&s)) {
        return Err("试算的波次计时超出 0 至 604800 秒".into());
    }
    Ok(
        json!({"before":before,"target":target,"end":end,"sites":f.data["portal_count"],"pending":f.data["spawn_tasks"],
        "phase":f.data["phase"],"irreversible":end,"locked":op=="lock"}),
    )
}

fn sites(f: &Frame, points: Vec<Vec<i32>>, duration: f64, signature: &str) -> Result<Value> {
    if signature != f.signature || !(1.0..=3600.).contains(&duration) {
        return Err("落点来源已变化或时长不在 1 至 3600 秒".into());
    }
    let points = crate::portal_director::clean_points(points)?;
    let mut out = Vec::new();
    for (x, y) in points {
        let (clear, water) = cell(f, x as usize, y as usize)?;
        let support = if y as usize + 1 < f.height {
            f.layers.as_ref().unwrap().w2[(y as usize + 1) * f.width + x as usize] != 65535
        } else {
            false
        };
        let overlap = f.data["sites"]
            .as_array()
            .map(|rows| rows.iter().any(|v| v["col"] == x && v["row"] == y));
        out.push(json!({"col":x,"row":y,"clear":clear,"water":water,"support":support,"existing":overlap}));
    }
    Ok(
        json!({"night":f.data["night"],"phase":f.data["phase"],"waiting":f.data["state"]==0,
        "enabled":f.data["enabled"]==1,"duration":duration,"points":out}),
    )
}

pub(super) fn layout(f: &Frame, batch: &crate::object_layout::Batch) -> Result<Value> {
    let mut rows = Vec::new();
    let mut candidates = 0;
    for p in batch.points()? {
        let mut item = json!(p);
        if p.col < 0 || p.row < 0 || p.col as usize >= f.width || p.row as usize >= f.height {
            item["reason"] = json!("越界");
        } else {
            let (x, y) = (p.col as usize, p.row as usize);
            let (clear, water) = cell(f, x, y)?;
            let existing = f
                .rows
                .values()
                .filter(|(_, o)| o["col"] == x && o["row"] == y)
                .map(|r| &r.0)
                .collect::<Vec<_>>();
            let reason = if !existing.is_empty() {
                "已有对象"
            } else if !clear {
                "地形占用或有标记"
            } else {
                candidates += 1;
                ""
            };
            item["reason"] = json!(reason);
            item["existing"] = json!(existing);
            item["water"] = json!(water);
            item["support"] = json!((y + 1 < f.height)
                .then(|| f.layers.as_ref().unwrap().w2[(y + 1) * f.width + x] != 65535));
        }
        rows.push(item);
    }
    Ok(
        json!({"candidates":candidates,"skipped":rows.len()-candidates,"rows":rows,"preserved":f.rows.len(),
        "actual_footprint":null,"inserted":0}),
    )
}

pub(super) fn build(kind: Scene, f: &Frame, request: Request) -> Result<Value> {
    use Request::*;
    match (kind, request) {
        (Scene::Pets, Heal { index, percent }) => heal(f, index, percent),
        (
            Scene::Pets,
            Pets {
                species,
                count,
                house,
                limit,
                automatic,
            },
        ) => pets(f, &species, count, house, limit, automatic),
        (
            Scene::Doors,
            Door {
                index,
                operation,
                seconds,
                elapsed,
            },
        ) => door(f, index, &operation, seconds, elapsed),
        (Scene::Doors, Duration { multiplier }) => duration(f, multiplier),
        (Scene::Collect, Collect { point, drops }) => collect(f, point, &drops),
        (Scene::Pandora, Pandora { key, seconds }) => pandora(f, key, seconds),
        (Scene::Waves, Wave { operation, seconds }) => wave(f, &operation, seconds),
        (
            Scene::Waves,
            Sites {
                points,
                duration,
                signature,
            },
        ) => sites(f, points, duration, &signature),
        _ => Err("操作与当前场景不符".into()),
    }
}
