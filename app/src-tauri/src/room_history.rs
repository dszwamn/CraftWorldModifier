//! User-requested structure evidence. A report is a comparison, never a
//! deletion target or proof that a particular save was loaded.
pub(super) mod generation;
use crate::{
    reports,
    save_snapshots::{digest, unique_id},
};
use ctw_structure::{
    object_plan::{Anchor, Area},
    room_review::{Baseline, Outline, World},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
};

const FORMAT: &str = "ctw-room-observation/1";
type Result<T> = std::result::Result<T, String>;

pub(super) struct Frame {
    pub world: World,
    pub signature: String,
    pub pid: u32,
}
pub(super) fn snapshot(
    width: usize,
    height: usize,
    tiles: &[(u16, u16)],
    names: &BTreeMap<u16, String>,
    objects: &[Value],
    signature: &str,
    pid: u32,
) -> Option<Frame> {
    if names.is_empty() && tiles.iter().any(|tile| *tile != (u16::MAX, u16::MAX)) {
        return None;
    }
    let objects = objects.iter().map(anchor).collect::<Option<Vec<_>>>()?;
    let world = World {
        width,
        height,
        materials: names.clone(),
        tiles: tiles.to_vec(),
        objects,
    };
    Some(Frame {
        world,
        signature: signature.to_owned(),
        pid,
    })
}
fn anchor(v: &Value) -> Option<Anchor> {
    Some(Anchor {
        id: v["id"].as_str()?.to_owned(),
        col: v["col"].as_u64()?.try_into().ok()?,
        row: v["row"].as_u64()?.try_into().ok()?,
    })
}

pub(super) fn key(row: &Value, pid: u32, signature: &str) -> Option<String> {
    let template = row["template_match"].as_object()?;
    let mut identities = Vec::new();
    for expected in template.get("objects")?.as_array()? {
        let a = anchor(expected)?;
        let mut matches = row["linked_objects"]
            .as_array()?
            .iter()
            .filter(|o| anchor(o).as_ref() == Some(&a));
        identities.push(matches.next()?.get("instance_key")?.as_str()?);
        if matches.next().is_some() {
            return None;
        }
    }
    if identities.is_empty() {
        return None;
    }
    let bytes = serde_json::to_vec(&(pid, signature, template, identities)).ok()?;
    Some(digest(&bytes))
}

pub(super) fn outline(row: &Value) -> Option<Outline> {
    let t = &row["template_match"];
    let b = &t["bounds"];
    let get = |k: &str| usize::try_from(b[k].as_u64()?).ok();
    let (left, top) = (get("col")?, get("row")?);
    let area = Area {
        left,
        top,
        right: left.checked_add(get("width")?.checked_sub(1)?)?,
        bottom: top.checked_add(get("height")?.checked_sub(1)?)?,
    };
    let expected = serde_json::from_value(t["expected"].clone()).ok()?;
    let objects = t["objects"]
        .as_array()?
        .iter()
        .map(anchor)
        .collect::<Option<Vec<_>>>()?;
    Some(Outline {
        area,
        expected,
        objects,
    })
}
pub(super) fn label(row: &Value) -> String {
    let t = &row["template_match"];
    let name = t["file"].as_str().unwrap_or("portal.map");
    if let Some(n) = t["variant"].as_u64() {
        format!("{name} · 组合 {n}")
    } else {
        name.to_owned()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    format: String,
    captured_ms: u64,
    baseline: Baseline,
    sha256: String,
}
impl Record {
    fn fingerprint(ms: u64, baseline: &Baseline) -> Result<String> {
        serde_json::to_vec(&(FORMAT, ms, baseline))
            .map(|b| digest(&b))
            .map_err(|e| e.to_string())
    }
    fn from_frame(row: &Value, world: World) -> Result<Self> {
        Self::at(row, world, crate::now_ms())
    }
    fn at(row: &Value, world: World, captured_ms: u64) -> Result<Self> {
        let baseline = Baseline {
            outline: outline(row).ok_or("无法核对登记图层与对象")?,
            world,
            label: label(row),
        };
        baseline.validate()?;
        let sha256 = Self::fingerprint(captured_ms, &baseline)?;
        Ok(Self {
            format: FORMAT.to_owned(),
            captured_ms,
            baseline,
            sha256,
        })
    }
    fn parse(input: &str) -> Result<Self> {
        if input.len() > 24 * 1024 * 1024 {
            return Err("对照文件超过 24 MB".into());
        }
        let record: Self = serde_json::from_str(input).map_err(|_| "不是有效的结构基准文件")?;
        record.validate()?;
        Ok(record)
    }
    fn validate(&self) -> Result<()> {
        if self.format != FORMAT
            || Self::fingerprint(self.captured_ms, &self.baseline)? != self.sha256
        {
            return Err("基准格式或摘要不匹配，请选择原始对照文件".into());
        }
        self.baseline.validate()?;
        Ok(())
    }
    fn info(&self) -> Value {
        let b = &self.baseline;
        json!({"label":b.label,"captured_ms":self.captured_ms,"sha256":self.sha256,"area":b.outline.area,
            "cells":b.outline.expected.len(),"layers":b.outline.expected.iter().map(|(_,a,b)|usize::from(a.is_some())+usize::from(b.is_some())).sum::<usize>(),
            "objects":b.outline.objects.len(),"width":b.world.width,"height":b.world.height})
    }
}

fn read() -> Result<(Value, Frame)> {
    let mut frame = None;
    let scan = crate::scan_rooms_with_frame(Some(&mut frame));
    if scan["ok"] != true {
        return Err(scan["error"].as_str().unwrap_or("结构扫描失败").to_owned());
    }
    let frame = frame.ok_or("当前地图没有可核对的材质字典，请保存到磁盘后重新读取")?;
    Ok((scan, frame))
}
struct Saved {
    token: String,
    record: Arc<Record>,
}
static LAST: Mutex<Option<Saved>> = Mutex::new(None);
fn remember(record: Arc<Record>) -> Result<String> {
    let token = unique_id();
    *LAST.lock().map_err(|_| "结构基准不可用")? = Some(Saved {
        token: token.clone(),
        record,
    });
    Ok(token)
}
fn previous(token: &str) -> Result<Arc<Record>> {
    LAST.lock()
        .map_err(|_| "结构基准不可用")?
        .as_ref()
        .filter(|r| r.token == token)
        .map(|r| r.record.clone())
        .ok_or("基准已变更，请重新选择文件".into())
}

fn selected<'a>(scan: &'a Value, key: &str) -> Result<&'a Value> {
    if key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("缺少结构标识".into());
    }
    let mut rows = scan["structures"]
        .as_array()
        .ok_or("登记列表缺失")?
        .iter()
        .filter(|r| r["review_key"] == key);
    let row = rows.next().ok_or("模板图层或对象已变化，请重新扫描")?;
    if rows.next().is_some() {
        return Err("登记与基准不唯一".into());
    }
    Ok(row)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn export_room_baseline(review_key: String) -> Value {
    let result = (|| -> Result<Value> {
        let (scan, frame) = read()?;
        let row = selected(&scan, &review_key)?;
        let record = Arc::new(Record::from_frame(row, frame.world)?);
        let doc = serde_json::to_value(&*record).map_err(|e| e.to_string())?;
        let path =
            reports::publish_json(&reports::output_dir("room_reviews")?, "room-baseline", &doc)?;
        let stored = Record::parse(&std::fs::read_to_string(&path).map_err(|e| e.to_string())?)?;
        if stored.sha256 != record.sha256 {
            return Err("导出的对照文件校验失败".into());
        }
        let token = remember(record.clone())?;
        Ok(
            json!({"ok":true,"read_only":true,"review_key":review_key,"token":token,
            "info":record.info(),"path":path,"pid":frame.pid,"signature":frame.signature}),
        )
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

fn difference(record: &Record, frame: &Frame, scan: &Value) -> Result<Value> {
    let changes = record.baseline.compare(&frame.world)?;
    let distant_limit = changes.distant_populated / 1000;
    let comparable = changes.distant_populated > 0 && changes.distant_count <= distant_limit;
    let mut same_templates = Vec::new();
    for row in scan["structures"].as_array().ok_or("登记列表缺失")? {
        if !row["template_match"].is_object() {
            continue;
        }
        let Some(outline) = outline(row) else {
            continue;
        };
        let name = label(row);
        if name.split(" · ").next() == record.baseline.label.split(" · ").next() {
            same_templates
                .push(json!({"label":name,"area":outline.area,"objects":outline.objects}));
        }
    }
    Ok(
        json!({"ok":true,"read_only":true,"can_delete":false,"same_world_confirmed":false,
        "info":record.info(),"changes":changes,"comparable":comparable,"distant_limit":distant_limit,
        "templates":same_templates,"pid":frame.pid,"signature":frame.signature}),
    )
}
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn compare_room_baseline(token: Option<String>, document: Option<String>) -> Value {
    let result = (|| -> Result<Value> {
        let record = match (&token, document) {
            (Some(id), None) => previous(id)?,
            (None, Some(input)) => Arc::new(Record::parse(&input)?),
            _ => return Err("请选择一份结构基准".into()),
        };
        let (scan, frame) = read()?;
        let mut result = difference(&record, &frame, &scan)?;
        result["token"] = json!(if let Some(id) = token {
            id
        } else {
            remember(record)?
        });
        Ok(result)
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> (Frame, Value) {
        let obj =
            json!({"id":"door","col":2,"row":2,"instance_key":"temporary","address":"temporary"});
        let frame = snapshot(
            6,
            6,
            &[(0, 1); 36],
            &BTreeMap::from([(0, "stone".into()), (1, "iron".into())]),
            &[obj.clone()],
            "tempmap",
            17,
        )
        .unwrap();
        let row = json!({"linked_objects":[obj],"template_match":{"file":"test.map","record_index":1,
            "objects":[{"id":"door","col":2,"row":2}],"bounds":{"col":2,"row":2,"width":1,"height":1},"expected":[[0,0,null]]}});
        (frame, row)
    }
    #[test]
    fn change_of_instance_or_layers_invalidates_request_and_capture_omits_runtime_identity() {
        let (frame, mut row) = sample();
        let first = key(&row, 17, "tempmap").unwrap();
        assert_ne!(Some(first.clone()), key(&row, 18, "tempmap"));
        assert_ne!(Some(first.clone()), key(&row, 17, "different"));
        row["linked_objects"][0]["instance_key"] = json!("other");
        assert_ne!(Some(first.clone()), key(&row, 17, "tempmap"));
        let record = Record::from_frame(&row, frame.world).unwrap();
        let doc = serde_json::to_string(&record).unwrap();
        for field in [
            "address",
            "signature",
            "tempmap",
            "temporary",
            "instance_key",
            "record_index",
            "pid",
        ] {
            assert!(!doc.contains(field));
        }
        let roundtrip = Record::parse(&doc).unwrap();
        assert_eq!(roundtrip.baseline, record.baseline);
        assert!(Record::parse(&doc.replace("test.map", "other.map")).is_err());
        row["linked_objects"][0]["instance_key"] = Value::Null;
        assert_eq!(key(&row, 17, "tempmap"), None);
    }
    #[test]
    fn missing_room_and_changed_outside_are_not_conflated_with_verified_ownership() {
        let (mut frame, row) = sample();
        let record = Record::from_frame(&row, frame.world.clone()).unwrap();
        let scan = json!({"structures":[row]});
        let same = difference(&record, &frame, &scan).unwrap();
        assert_eq!(same["templates"].as_array().unwrap().len(), 1);
        assert_eq!(same["changes"]["unchanged"], 1);
        assert_eq!(same["comparable"], true);
        assert_eq!(same["same_world_confirmed"], false);
        frame.world.tiles[14] = (65535, 0);
        frame.world.objects.clear();
        let removed = difference(&record, &frame, &json!({"structures":[]})).unwrap();
        assert_eq!(removed["changes"]["cleared"], 1);
        assert_eq!(removed["changes"]["other_count"], 1);
        assert_eq!(removed["changes"]["absent_objects"][0]["id"], "door");
        assert_eq!(removed["can_delete"], false);
        frame.world.tiles[0] = (65535, 65535);
        let stale = difference(&record, &frame, &scan).unwrap();
        assert_eq!(stale["comparable"], false);
    }
}
