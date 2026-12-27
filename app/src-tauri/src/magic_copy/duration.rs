//! F040. Prepare one editable input for F039. The XML may contain a permanent
//! portal, alternate items, and an unrelated world default. Never substitute
//! those for the ordinary timed spell or derive a value from an active door.
use super::*;

fn seconds(base: i32, multiplier: f64) -> Result<i32> {
    if base <= 0 || !(0.01..=1000.).contains(&multiplier) {
        return Err("时长倍率需在 0.01 至 1000 之间，原值需大于零".into());
    }
    let value = f64::from(base) * multiplier;
    // Allow at most the representation error of the decimal multiplier.
    let rounded = value.round();
    if (value - rounded).abs() > 2. * f64::EPSILON * value
        || !(1.0..=f64::from(i32::MAX)).contains(&rounded)
    {
        return Err("法术副本要求整秒，目标需在 1 至 2147483647 秒之间，请调整倍率".into());
    }
    if rounded == f64::from(base) {
        return Err("目标时长与原文件相同，无需带入".into());
    }
    Ok(rounded as i32)
}

fn plan(root: &Path, multiplier: f64, live: Option<&Value>) -> Result<Value> {
    let table = catalog(root)?;
    let mut hits = table["rows"]
        .as_array()
        .ok_or("法术目录无效")?
        .iter()
        .filter(|r| r["item"] == "mportal" && r["spell"] == "magic_portal");
    let row = hits
        .next()
        .ok_or("未找到普通魔法门 mportal，请手动核对法术副本")?;
    if hits.next().is_some() {
        return Err("多个来源定义了普通门 mportal，请在法术副本中手选来源".into());
    }
    let field = |name: &str| -> Result<(&str, i32)> {
        let value = row["fields"]
            .as_array()
            .and_then(|fields| {
                fields
                    .iter()
                    .find(|f| f["name"] == name && f["kind"] == "int" && f["reason"].is_null())
            })
            .and_then(|f| f["value"].as_str())
            .ok_or_else(|| format!("普通门的 {name} 未定义或为保留值"))?;
        Ok((value, value.parse().map_err(|_| "普通门参数格式不正确")?))
    };
    let (before, base) = field("time")?;
    if let Some(observed) = live {
        for name in ["time", "use_mana", "radius"] {
            if observed[name].as_i64() != Some(i64::from(field(name)?.1)) {
                return Err(format!("本局普通门的 {name} 与文件不一致，请手动核对来源"));
            }
        }
    }
    let target = seconds(base, multiplier)?;
    let change = Change {
        file: row["file"].as_str().ok_or("缺少文件名")?.into(),
        file_revision: row["file_revision"].as_str().ok_or("缺少文件摘要")?.into(),
        index: row["index"].as_u64().ok_or("缺少物品位置")? as usize,
        item: "mportal".into(),
        spell: "magic_portal".into(),
        field: "time".into(),
        before: before.into(),
        after: target.to_string(),
    };
    let checked = Preview::build(root, vec![change])?;
    Ok(
        json!({"ok":true,"read_only":true,"applied":false,"verified_rollback":true,
        "revision":checked.revision,"change":checked.project.changes[0],
        "original":base,"target":target,"multiplier":multiplier}),
    )
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn prepare_portal_duration_copy(multiplier: f64, token: Option<String>) -> Value {
    reply(using_root(|root| {
        let live = token
            .as_deref()
            .map(crate::scene_review::door_spell)
            .transpose()?;
        if live.is_some() && crate::local_data::different_installation(root) != Some(false) {
            return Err("本局安装位置与文件目录不一致，请恢复自动识别或手动打开法术副本".into());
        }
        let mut r = plan(root, multiplier, live.as_ref().map(|(_, v)| v))?;
        r["token"] = json!(token);
        r["pid"] = json!(live.map(|(pid, _)| pid));
        Ok(r)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SOURCE: &str = concat!(
        "<root><!-- <item name='mportal' properties='magic,magic_portal,time=60'/> -->",
        "<item name='mportal_s' properties='magic,magic_portal,time=-1'/>",
        "<item name='mportal' properties='magic,magic_portal,time=240,use_mana=2,radius=1'/>",
        "<item name='mportal_fake' properties='magic,magic_portal_fake,time=300'/></root>"
    );
    fn sample(root: &Path) {
        fs::create_dir_all(root.join("data")).unwrap();
        fs::write(root.join("data/items.xml"), SOURCE).unwrap();
        fs::write(
            root.join("data/world.xml"),
            "<param name='DefaultMagicPortalTime' value='300'/>",
        )
        .unwrap();
    }
    #[test]
    fn portal_copy_changes_only_the_timed_item_and_rejects_stale_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        sample(root);
        let v = json!({"time":240,"radius":1,"use_mana":2});
        let r = plan(root, 2.5, Some(&v)).unwrap();
        assert_eq!(r, plan(root, 2.5, None).unwrap());
        let change: Change = serde_json::from_value(r["change"].clone()).unwrap();
        let p = Preview::build(root, vec![change.clone()]).unwrap();
        assert_eq!(p.revision, r["revision"]);
        assert_eq!(p.outputs.len(), 1);
        assert_eq!(
            p.outputs[Path::new("data/items.xml")],
            SOURCE.replace("time=240", "time=600").as_bytes()
        );
        assert_eq!(
            fs::read(root.join("data/items.xml")).unwrap(),
            SOURCE.as_bytes()
        );
        for name in ["time", "radius", "use_mana"] {
            let mut changed = v.clone();
            changed[name] = json!(300);
            assert!(plan(root, 2.5, Some(&changed)).is_err());
        }
        fs::write(
            root.join("data/items.xml"),
            SOURCE.replace("time=240", "time=120"),
        )
        .unwrap();
        assert!(Preview::build(root, vec![change]).is_err());
    }
    #[test]
    fn portal_variants_duplicate_sources_and_missing_values_are_not_substitutes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        sample(root);
        for text in [
            SOURCE.replace("time=240", "time=-1"),
            SOURCE.replace("time=240", "time=0"),
            SOURCE.replace("time=240", "time=240,time=300"),
            SOURCE.replace("name='mportal'", "name='other'"),
        ] {
            fs::write(root.join("data/items.xml"), text).unwrap();
            assert!(plan(root, 2., None).is_err());
        }
        sample(root);
        fs::create_dir_all(root.join("mods/other/data")).unwrap();
        fs::write(root.join("mods/other/data/items_1.xml"), SOURCE).unwrap();
        assert!(plan(root, 2., None).unwrap_err().contains("多个来源"));
    }
    #[test]
    fn duration_never_truncates_or_silently_saturates() {
        assert_eq!(seconds(240, 1.5).unwrap(), 360);
        assert_eq!(seconds(100, 1.15).unwrap(), 115);
        assert_eq!(seconds(100, 0.01).unwrap(), 1);
        assert_eq!(seconds(240, 1000.).unwrap(), 240000);
        for m in [
            0.,
            0.001,
            0.011,
            1.,
            1.001,
            1000.01,
            f64::NAN,
            f64::INFINITY,
        ] {
            assert!(seconds(240, m).is_err());
        }
        assert!(seconds(i32::MAX, 2.).is_err());
    }
}
