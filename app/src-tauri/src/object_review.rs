//! Preview and recheck only read ordinary anchors. The separate apply command
//! consumes one confirmed review and requires a supported editable session.
pub(crate) mod apply;
pub(crate) mod archive;
use crate::{reports, save_snapshots::unique_id, world_objects};
use ctw_structure::object_plan::{
    compare, project_session, Action, Anchor, Area, CopyPoint, Projection,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
};

type Result<T> = std::result::Result<T, String>;
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Pick {
    address: String,
    #[serde(default)]
    serial: Option<u32>,
    id: String,
    col: usize,
    row: usize,
}
#[derive(Clone)]
pub(super) struct Scene {
    pid: u32,
    signature: String,
    world_session: Option<String>,
    width: usize,
    height: usize,
    rows: BTreeMap<String, Anchor>,
    serials: BTreeMap<String, u32>,
    bound_items: BTreeSet<String>,
    removable: BTreeSet<String>,
    current_build: bool,
}
impl Scene {
    fn from_scan(scan: &Value, pid: u32, sig: &str, width: usize, height: usize) -> Result<Self> {
        if pid == 0
            || sig.is_empty()
            || scan["state"] != "verified"
            || scan["precise"] != false
            || !(1..=1000).contains(&width)
            || !(1..=1000).contains(&height)
            || width * height > 200000
        {
            return Err("无法确认本次地图和普通锚点列表".into());
        }
        let all = world_objects::complete_scan(scan, pid, sig)
            .filter(|r| r.len() <= 20000)
            .ok_or("列表不完整或当前地图已变化")?;
        let mut rows = BTreeMap::new();
        let mut serials = BTreeMap::new();
        let mut bound_items = BTreeSet::new();
        let mut removable = BTreeSet::new();
        let current_build = scan["build"] == ctw_memory::STEAM_27594712;
        for obj in all {
            let key = obj["address"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("对象没有实例标识")?
                .to_ascii_lowercase();
            if current_build && obj["registered"] == true {
                if let Some(serial) = obj["serial"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|n| *n > 0 && *n < u32::MAX)
                {
                    serials.insert(key.clone(), serial);
                    if let Some(id) = obj["id"].as_str().filter(|id| {
                        *id == obj["item_id"]
                            && (crate::special_entities::policy::known(id)
                                || crate::special_entities::policy::map_target(id).is_some())
                    }) {
                        bound_items.insert(key.clone());
                        if crate::special_entities::policy::removal_allowed(id, obj) {
                            removable.insert(key.clone());
                        }
                    }
                }
            }
            let anchor = Anchor {
                id: obj["id"].as_str().ok_or("对象标识缺失")?.to_owned(),
                col: obj["col"].as_u64().ok_or("横坐标无效")? as usize,
                row: obj["row"].as_u64().ok_or("纵坐标无效")? as usize,
            };
            if anchor.col >= width || anchor.row >= height || rows.insert(key, anchor).is_some() {
                return Err("锚点越界或实例重复".into());
            }
        }
        Ok(Self {
            pid,
            signature: sig.to_owned(),
            world_session: None,
            width,
            height,
            rows,
            serials,
            bound_items,
            removable,
            current_build,
        })
    }
    fn live(pid: u32, signature: &str, expected_world_session: Option<&str>) -> Result<Self> {
        let mut process =
            ctw_memory::LiveProcess::attach(super::GAME_EXE).map_err(|e| e.to_string())?;
        if process.pid != pid {
            return Err("游戏已切换，请重新读取对象".into());
        }
        let scene = Self::read(&mut process, Some(signature))?;
        if expected_world_session.is_some()
            && scene.world_session.as_deref() != expected_world_session
        {
            return Err("世界会话已变化，请重新读取对象".into());
        }
        Ok(scene)
    }
    pub(super) fn read(
        process: &mut ctw_memory::LiveProcess,
        signature: Option<&str>,
    ) -> Result<Self> {
        let base = process.base;
        let dims = super::map_dimensions(process, base)?;
        let scan = world_objects::scan_from(process, dims, Some(false), false)?;
        let sig = signature
            .or_else(|| scan["signature"].as_str())
            .ok_or("缺少地图标识")?;
        let mut scene = Self::from_scan(&scan, process.pid, sig, dims.2 as usize, dims.3 as usize)?;
        scene.world_session = super::world_session::source(process);
        if scene.world_session.is_none() {
            return Err("当前世界会话无法确认，请重新读取对象".into());
        }
        Ok(scene)
    }
    pub(super) fn unchanged(&self, current: &Self) -> Result<()> {
        if self.pid != current.pid
            || self.signature != current.signature
            || self.world_session != current.world_session
            || self.width != current.width
            || self.height != current.height
            || self.rows != current.rows
            || self.serials != current.serials
            || self.bound_items != current.bound_items
            || self.current_build != current.current_build
        {
            return Err("地图或对象已变化，请刷新后再选择".into());
        }
        Ok(())
    }
    pub(super) fn approved_serial(&self, address: &str) -> Option<u32> {
        let key = address.to_ascii_lowercase();
        self.removable
            .contains(&key)
            .then(|| self.serials.get(&key).copied())
            .flatten()
    }
    // Also check the most recent snapshot, including after the original
    // scene was compared. Moving an item need not change its serial.
    pub(super) fn matches_removal(&self, address: &str, row: &Value) -> bool {
        let key = address.to_ascii_lowercase();
        self.rows.get(&key).is_some_and(|a| {
            row["id"] == a.id
                && row["col"] == a.col
                && row["row"] == a.row
                && self
                    .approved_serial(&key)
                    .is_some_and(|n| row["serial"] == n)
                && crate::special_entities::policy::removal_allowed(&a.id, row)
        })
    }
    pub(super) fn validate_removal(&self, cells: &[Vec<i32>], targets: &[u32]) -> Result<()> {
        let mut area = BTreeSet::new();
        for cell in cells {
            let &[x, y] = cell.as_slice() else {
                return Err("选区格坐标无效".into());
            };
            if x < 0 || y < 0 || x as usize >= self.width || y as usize >= self.height {
                return Err("选区格超出地图".into());
            }
            area.insert((x as usize, y as usize));
        }
        let mut seen = BTreeSet::new();
        if targets.is_empty()
            || targets.iter().any(|id| {
                !seen.insert(id)
                    || !self
                        .rows
                        .get(&format!("0x{id:08x}"))
                        .is_some_and(|a| area.contains(&(a.col, a.row)))
            })
        {
            return Err("对象已离开选区、重复或失效，请重新选择".into());
        }
        Ok(())
    }
    fn anchors(&self) -> Vec<Anchor> {
        self.rows.values().cloned().collect()
    }
}
struct Review {
    key: String,
    scene: Scene,
    projection: Projection,
    selected: Vec<String>,
    custom_copy: bool,
}
impl Review {
    #[cfg(test)]
    fn create(scene: Scene, picks: &[Pick], area: Area, action: Action) -> Result<Self> {
        Self::with_copy_points(scene, picks, area, action, None)
    }
    fn with_copy_points(
        scene: Scene,
        picks: &[Pick],
        area: Area,
        action: Action,
        copy_points: Option<&[CopyPoint]>,
    ) -> Result<Self> {
        let limit = if copy_points.is_some() { 32 } else { 512 };
        if !(1..=limit).contains(&picks.len()) {
            return Err(format!("请选择 1 至 {limit} 个锚点"));
        }
        let indexed: BTreeMap<_, _> = scene
            .rows
            .iter()
            .enumerate()
            .map(|(i, (k, a))| (k, (i, a)))
            .collect();
        let mut selected = Vec::with_capacity(picks.len());
        let mut indices = Vec::with_capacity(picks.len());
        for p in picks {
            let key = p.address.to_ascii_lowercase();
            let &(index, anchor) = indexed
                .get(&key)
                .ok_or("有对象已离开或被替换，请重新选择")?;
            if scene.current_build && p.serial != scene.serials.get(&key).copied() {
                return Err("所选对象的个体编号已变化，请刷新后重新选择".into());
            }
            if anchor.id != p.id || anchor.col != p.col || anchor.row != p.row {
                return Err("有对象的类型或坐标已变化，请重新选择".into());
            }
            selected.push(key);
            indices.push(index);
        }
        let serials = scene.current_build.then(|| {
            scene
                .rows
                .keys()
                .map(|key| scene.serials.get(key).copied())
                .collect::<Vec<_>>()
        });
        let projection = project_session(
            (scene.width, scene.height),
            &scene.anchors(),
            area,
            &indices,
            action,
            serials.as_deref(),
            copy_points,
        )?;
        Ok(Self {
            key: unique_id(),
            scene,
            projection,
            custom_copy: copy_points.is_some(),
            selected,
        })
    }
    fn summary(&self) -> Value {
        let p = &self.projection;
        let source_serials: Vec<_> = self
            .selected
            .iter()
            .map(|key| self.scene.serials.get(key).copied())
            .collect();
        json!({"ok":true,"read_only":true,"executed":false,"key":self.key,"pid":self.scene.pid,
            "signature":self.scene.signature,"world_session":self.scene.world_session,"area":p.area,"action":p.action,"source":p.source,"copies":p.copies,
            "source_serials":source_serials,"custom_copy":self.custom_copy,"exportable":true,
            "before":self.scene.rows.len(),"after":p.expected.len(),"inside":p.unselected_inside,
            "outside":p.unselected_outside,"shared":p.shared_cells})
    }
    fn check(&self, current: &Scene) -> Result<Value> {
        let prev = &self.scene;
        if prev.pid != current.pid
            || prev.signature != current.signature
            || prev.world_session != current.world_session
            || prev.width != current.width
            || prev.height != current.height
        {
            return Err("地图已切换，请重新选择".into());
        }
        let now = current.anchors();
        let actual = compare(&prev.anchors(), &now);
        let expected = compare(&self.projection.expected, &now);
        let now_set: BTreeSet<_> = now.iter().collect();
        let changed: Vec<_> = prev
            .rows
            .iter()
            .filter_map(|(k, a)| {
                ((current.rows.get(k) != Some(a) || prev.serials.get(k) != current.serials.get(k))
                    && now_set.contains(a))
                .then_some(a)
            })
            .collect();
        let mut result = self.summary();
        result["same_instances"] = json!(prev.unchanged(current).is_ok());
        result["replaced"] = json!(changed);
        result["actual"] = json!(actual);
        result["vs_projection"] = json!(expected);
        Ok(result)
    }
    fn removal_still_allowed(&self, current: &Scene) -> bool {
        self.projection.action != Action::Remove
            || !self.scene.current_build
            || self
                .selected
                .iter()
                .all(|key| current.removable.contains(key))
    }
    fn report(&self) -> Result<Value> {
        archive::document(
            self.scene.width,
            self.scene.height,
            self.scene.anchors(),
            self.projection.clone(),
            self.custom_copy,
            crate::now_ms(),
        )
    }
}

static LAST: Mutex<Option<Arc<Review>>> = Mutex::new(None);
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn preview_object_selection(
    pid: u32,
    signature: String,
    world_session: String,
    area: Area,
    selected: Vec<Pick>,
    action: Action,
    copy_points: Option<Vec<CopyPoint>>,
) -> Value {
    let result = (|| -> Result<Value> {
        let scene = Scene::live(pid, &signature, Some(&world_session))?;
        let review =
            Review::with_copy_points(scene, &selected, area, action, copy_points.as_deref())?;
        let mut value = review.summary();
        value["can_apply"] = json!(apply::available(&review));
        *LAST.lock().map_err(|_| "对象预览不可用")? = Some(Arc::new(review));
        Ok(value)
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn recheck_object_selection(key: String, export: bool) -> Value {
    let result = (|| -> Result<Value> {
        let review = LAST
            .lock()
            .map_err(|_| "对象预览不可用")?
            .as_ref()
            .filter(|r| r.key == key)
            .cloned()
            .ok_or("预览已更新，请重新选择")?;
        let scene = Scene::live(
            review.scene.pid,
            &review.scene.signature,
            review.scene.world_session.as_deref(),
        )?;
        let mut value = review.check(&scene)?;
        value["can_apply"] = json!(
            value["same_instances"] == true
                && review.removal_still_allowed(&scene)
                && apply::available(&review)
        );
        if export {
            if value["same_instances"] != true {
                return Err("对象清单已变化，已取消导出。请重新读取".into());
            }
            let report = review.report()?;
            let path = reports::publish_compact_json(
                &reports::output_dir("reports")?,
                "object-review",
                &report,
            )?;
            value["path"] = json!(path);
        }
        Ok(value)
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[cfg(test)]
mod tests {
    use super::*;
    const AREA: Area = Area {
        left: 0,
        top: 0,
        right: 6,
        bottom: 6,
    };
    fn scan() -> Value {
        json!({"state":"verified","precise":false,"ok":true,"read_only":true,
            "identity_state":"verified","pid":31,"signature":"demo","count":3,
            "raw_count":3,"unreadable_objects":0,"transient_failures":0,
            "entities":[{"id":"portal","address":"0xa1","col":5,"row":6,
                "confidence":"verified","occupancy_state":"anchor-only"},
            {"id":"torch","address":"0xa2","col":5,"row":6,
                "confidence":"verified","occupancy_state":"anchor-only"},
            {"id":"door","address":"0xaf","col":9,"row":6,
                "confidence":"verified","occupancy_state":"anchor-only"}]})
    }
    fn parse(v: &Value) -> Result<Scene> {
        Scene::from_scan(v, 31, "demo", 12, 10)
    }
    fn pick() -> Pick {
        Pick {
            id: "portal".into(),
            address: "0xA1".into(),
            serial: None,
            col: 5,
            row: 6,
        }
    }
    fn registered_pair() -> (Value, [Pick; 2], [CopyPoint; 2]) {
        let mut s = scan();
        s["build"] = json!(ctw_memory::STEAM_27594712);
        let picks = [
            Pick {
                address: "0xA2".into(),
                id: "scroll_chest".into(),
                serial: Some(93),
                ..pick()
            },
            Pick {
                id: "dragon_egg".into(),
                serial: Some(71),
                ..pick()
            },
        ];
        for (obj, pick) in s["entities"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .zip(picks.iter().rev())
        {
            obj["id"] = json!(pick.id);
            obj["item_id"] = json!(pick.id);
            obj["registered"] = json!(true);
            obj["removable"] = json!(true);
            obj["serial"] = json!(pick.serial);
        }
        let points = [
            CopyPoint {
                source_serial: 93,
                col: 8,
                row: 4,
            },
            CopyPoint {
                source_serial: 71,
                col: 3,
                row: 2,
            },
        ];
        (s, picks, points)
    }
    #[test]
    fn custom_review_keeps_order_and_exports_only_anchors() {
        let (mut s, picks, points) = registered_pair();
        let action = Action::Copy { left: 8, top: 4 };
        let mut scene = parse(&s).unwrap();
        scene.world_session = Some("sample-world-session".into());
        let review =
            Review::with_copy_points(scene.clone(), &picks, AREA, action, Some(&points)).unwrap();
        assert_eq!(review.selected, ["0xa2", "0xa1"]);
        for reply in [review.summary(), review.check(&scene).unwrap()] {
            assert_eq!(reply["key"], review.key);
            assert_eq!(reply["action"], json!({"kind":"copy","left":8,"top":4}));
            assert_eq!(reply["custom_copy"], true);
            assert_eq!(reply["exportable"], true);
            assert_eq!(reply["source_serials"], json!([93, 71]));
            assert_eq!(
                reply["source"],
                json!([
                    {"id":"scroll_chest","col":5,"row":6},{"id":"dragon_egg","col":5,"row":6}
                ])
            );
            assert_eq!(
                reply["copies"],
                json!([
                    {"id":"scroll_chest","col":8,"row":4},{"id":"dragon_egg","col":3,"row":2}
                ])
            );
            assert_eq!(reply["after"], 5);
        }
        let report = review.report().unwrap();
        assert_eq!(report["format"], "ctw-object-review/3");
        assert_eq!(report["scope"], "individual_copy_counts");
        assert_eq!(report["projection"]["source"], review.summary()["source"]);
        assert_eq!(report["projection"]["copies"], review.summary()["copies"]);
        let encoded = report.to_string();
        for s in [
            "serial",
            "address",
            "0xa1",
            "0xa2",
            "pid",
            "signature",
            "demo",
            "session",
            // "unselected_inside" and "unselected_outside" are counts, not
            // the private "selected" array of live instance addresses.
            "\"selected\"",
            "key",
            "can_apply",
            &review.key,
        ] {
            assert!(!encoded.contains(s), "{s}");
        }
        let ordinary = Review::create(scene.clone(), &picks[..1], AREA, action).unwrap();
        assert_eq!(ordinary.summary()["custom_copy"], false);
        assert_eq!(ordinary.summary()["source_serials"], json!([93]));
        let document = ordinary.report().unwrap();
        assert_eq!(document["format"], "ctw-object-review/2");
        assert!(!document.to_string().contains("serial"));
        let explicit =
            Review::with_copy_points(scene, &picks[..1], AREA, action, Some(&points[..1])).unwrap();
        assert_eq!(explicit.projection, ordinary.projection);
        assert_eq!(
            explicit.report().unwrap()["scope"],
            "individual_copy_counts"
        );
        s["entities"][0]["serial"] = json!(75);
        let mut changed_scene = parse(&s).unwrap();
        changed_scene.world_session = review.scene.world_session.clone();
        let changed = review.check(&changed_scene).unwrap();
        assert_eq!(changed["same_instances"], false);
        assert_eq!(changed["source_serials"], json!([93, 71]));
        assert_eq!(changed["replaced"].as_array().unwrap().len(), 1);
    }
    #[test]
    fn explicit_review_checks_the_pick_against_the_registered_scan() {
        let (mut s, picks, points) = registered_pair();
        let action = Action::Copy { left: 8, top: 4 };
        let attempt = |scan: &Value, selected: &[Pick]| {
            Review::with_copy_points(parse(scan).unwrap(), selected, AREA, action, Some(&points))
        };
        for bad in [
            Pick {
                serial: None,
                ..picks[0].clone()
            },
            Pick {
                serial: Some(71),
                ..picks[0].clone()
            },
            Pick {
                address: "0xA1".into(),
                ..picks[0].clone()
            },
            Pick {
                id: "dragon_egg".into(),
                ..picks[0].clone()
            },
            Pick {
                col: 4,
                ..picks[0].clone()
            },
        ] {
            assert!(attempt(&s, &[bad, picks[1].clone()]).is_err());
        }
        s["entities"][1]["registered"] = json!(false);
        assert!(attempt(&s, &picks).is_err());
        s["entities"][1]["registered"] = json!(true);
        s["build"] = Value::Null;
        assert!(attempt(&s, &picks).is_err());
    }
    #[test]
    fn same_cell_registered_removal_exports_counts_but_still_requires_registration() {
        let (mut s, mut picks, _) = registered_pair();
        s["entities"][1]["id"] = json!("dragon_egg");
        s["entities"][1]["item_id"] = json!("dragon_egg");
        picks[0].id = "dragon_egg".into();
        let remove =
            |scan: &Value| Review::create(parse(scan).unwrap(), &picks[..1], AREA, Action::Remove);
        let review = remove(&s).unwrap();
        assert_eq!(review.summary()["source_serials"], json!([93]));
        assert_eq!(review.projection.shared_cells.len(), 1);
        assert_eq!(review.projection.expected.len(), 2);
        let report = review.report().unwrap();
        assert_eq!(report["scope"], "anchor_counts");
        assert!(!report.to_string().contains("serial"));
        assert!(review.removal_still_allowed(&review.scene));
        s["entities"][1]["removable"] = json!(false);
        let locked = parse(&s).unwrap();
        assert_eq!(review.check(&locked).unwrap()["same_instances"], true);
        assert!(!review.removal_still_allowed(&locked));
        s["entities"][0]["registered"] = json!(false);
        assert!(remove(&s).is_err());
        s["build"] = Value::Null;
        assert!(remove(&s).is_err());
    }
    #[test]
    fn superseded_serial_invalidates_a_selectable_address_at_the_same_cell() {
        let mut s = scan();
        s["build"] = json!(ctw_memory::STEAM_27594712);
        s["entities"][0]["id"] = json!("dragon_egg");
        s["entities"][0]["item_id"] = json!("dragon_egg");
        s["entities"][0]["registered"] = json!(true);
        s["entities"][0]["removable"] = json!(true);
        s["entities"][0]["serial"] = json!(53);
        let chosen = Pick {
            id: "dragon_egg".into(),
            serial: Some(53),
            ..pick()
        };
        let review = Review::create(
            parse(&s).unwrap(),
            std::slice::from_ref(&chosen),
            AREA,
            Action::Remove,
        )
        .unwrap();
        assert_eq!(review.scene.approved_serial("0xA1"), Some(53));
        let initial = &s["entities"][0];
        assert!(review.scene.matches_removal("0xA1", initial));
        for field in ["col", "row", "serial"] {
            let mut moved = initial.clone();
            moved[field] = json!(initial[field].as_u64().unwrap() + 1);
            assert!(!review.scene.matches_removal("0xA1", &moved));
        }
        let mut different = initial.clone();
        different["id"] = json!("scroll_chest");
        different["item_id"] = json!("scroll_chest");
        assert!(!review.scene.matches_removal("0xA1", &different));
        s["entities"][0]["serial"] = json!(54);
        let changed = parse(&s).unwrap();
        assert!(review.scene.unchanged(&changed).is_err());
        let delta = review.check(&changed).unwrap();
        assert_eq!(delta["same_instances"], false);
        assert_eq!(delta["replaced"].as_array().unwrap().len(), 1);
        assert!(Review::create(changed, &[chosen], AREA, Action::Remove).is_err());
    }
    #[test]
    fn report_omits_runtime_identity_and_recheck_distinguishes_reused_cell() {
        let mut scan = scan();
        let review =
            Review::create(parse(&scan).unwrap(), &[pick()], AREA, Action::Remove).unwrap();
        let report = review.report().unwrap().to_string();
        for s in ["address", "0xa1", "pid", "signature", "demo"] {
            assert!(!report.contains(s));
        }
        let baseline = review.check(&parse(&scan).unwrap()).unwrap();
        assert_eq!(baseline["same_instances"], true);
        assert_eq!(baseline["before"], 3);
        assert_eq!(baseline["after"], 2);
        assert_eq!(baseline["inside"], 1);
        assert_eq!(baseline["outside"], 1);
        assert_eq!(baseline["shared"][0]["id"], "torch");
        assert_eq!(baseline["vs_projection"]["unexpected"][0]["id"], "portal");
        scan["entities"][0]["address"] = json!("0xff");
        let changed = review.check(&parse(&scan).unwrap()).unwrap();
        assert_eq!(changed["same_instances"], false);
        assert_eq!(changed["actual"]["missing"], json!([]));
        assert_eq!(changed["replaced"][0]["id"], "portal");
        assert!(Review::create(parse(&scan).unwrap(), &[pick()], AREA, Action::Remove).is_err());
        scan["entities"].as_array_mut().unwrap().remove(0);
        scan["count"] = json!(2);
        let result = review.check(&parse(&scan).unwrap()).unwrap();
        assert_eq!(result["actual"]["missing"][0]["id"], "portal");
        assert_eq!(result["vs_projection"]["unexpected"], json!([]));
        assert_eq!(result["vs_projection"]["missing"], json!([]));
    }
    #[test]
    fn rejects_stale_scope_claims_bad_scans_and_changed_worker() {
        for (field, bad) in [
            ("pid", json!(7)),
            ("signature", json!("another")),
            ("precise", json!(true)),
            ("count", json!(2)),
            ("transient_failures", json!(1)),
            ("state", json!("stale")),
        ] {
            let mut data = scan();
            data[field] = bad;
            assert!(parse(&data).is_err());
        }
        for (field, bad) in [
            ("address", json!("0xa2")),
            ("col", json!(12)),
            ("id", json!("")),
        ] {
            let mut data = scan();
            data["entities"][0][field] = bad;
            assert!(parse(&data).is_err());
        }
        let mut data = scan();
        data["entities"][0]["row"] = json!(2);
        assert!(Review::create(parse(&data).unwrap(), &[pick()], AREA, Action::Remove).is_err());
        assert!(Review::create(
            parse(&scan()).unwrap(),
            &[pick()],
            Area { right: 4, ..AREA },
            Action::Remove
        )
        .is_err());
        let copy = Review::create(
            parse(&scan()).unwrap(),
            &[pick()],
            AREA,
            Action::Copy { left: 3, top: 4 },
        )
        .unwrap();
        assert_eq!(copy.summary()["after"], 4);
        assert_eq!(copy.summary()["copies"][0]["col"], 3);
        let mut moved = parse(&scan()).unwrap();
        moved.signature = "new".into();
        assert!(copy.check(&moved).is_err());
    }
}
