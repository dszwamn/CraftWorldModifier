//! Pure placement review shared by live map anchors, an explicitly selected
//! disk world's prototypes and template locations. No executable game action.
use crate::{save_map::Selected, save_snapshots::digest, SPECIAL_ENTITY_DEFINITIONS};
use ctw_structure::save_objects::{self, trials, Observation};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Batch {
    id: String,
    col: i32,
    row: i32,
    count: i32,
    spacing: i32,
}

fn allowed(id: &str) -> bool {
    SPECIAL_ENTITY_DEFINITIONS.iter().any(|v| v.0 == id && v.3)
}
fn single(id: &str) -> bool {
    matches!(id, "portal" | "home" | "pyramid_spawner")
}
pub(crate) fn catalog() -> Vec<Value> {
    SPECIAL_ENTITY_DEFINITIONS
        .iter()
        .filter(|v| v.3)
        .map(|v| json!({"id":v.0,"name":v.1,"category":v.2,"single":single(v.0)}))
        .collect()
}
#[derive(Clone, Serialize)]
pub(crate) struct Point {
    pub id: String,
    pub col: i32,
    pub row: i32,
}
impl Batch {
    pub(crate) fn count(&self) -> i32 {
        self.count
    }

    pub(crate) fn trial(
        &self,
        raw: &[u8],
        table: &Observation,
        width: usize,
        height: usize,
    ) -> Result<Value> {
        let mut plan = project(raw, table, width, height, &self.points()?)?;
        bind_layout(&mut plan, "batch", &json!(self))?;
        Ok(plan)
    }

    pub(crate) fn points(&self) -> Result<Vec<Point>> {
        if !allowed(&self.id) {
            return Err("对象不在允许试算的目录内".into());
        }
        if !(1..=16).contains(&self.count)
            || !(1..=12).contains(&self.spacing)
            || !(-1000..=1000).contains(&self.col)
            || !(-1000..=1000).contains(&self.row)
        {
            return Err("数量限 1 到 16，间距限 1 到 12 格，起点无效".into());
        }
        if self.count > 1 && single(&self.id) {
            return Err("这种对象只支持单个落点".into());
        }
        let cols = (f64::from(self.count).sqrt().ceil() as i32).max(1);
        Ok((0..self.count)
            .map(|i| Point {
                id: self.id.clone(),
                col: self.col + i % cols * self.spacing,
                row: self.row + i / cols * self.spacing,
            })
            .collect())
    }
}

/// Bind every proposed point, including the skipped ones, to the source and
/// parameters. A partial trial cannot be reused with a shorter request.
pub(crate) fn bind_layout(plan: &mut Value, kind: &str, input: &Value) -> Result<()> {
    if plan["verified"] == true {
        let bytes = serde_json::to_vec(&("ctw-placement-review/1", kind, input, &*plan))
            .map_err(|e| e.to_string())?;
        plan["layout_revision"] = json!(digest(&bytes));
    }
    Ok(())
}

fn project(
    raw: &[u8],
    table: &Observation,
    width: usize,
    height: usize,
    positions: &[Point],
) -> Result<Value> {
    if positions.len() > 4096 {
        return Err("超过可核对的模板位置上限".into());
    }
    let mut anchors = BTreeMap::new();
    let mut examples = BTreeMap::<&str, Vec<u32>>::new();
    for o in &table.objects {
        *anchors.entry((o.col, o.row)).or_insert(0usize) += 1;
        if o.anchor().is_some() {
            examples.entry(&o.id).or_default().push(o.serial)
        }
    }
    let mut cells = BTreeMap::new();
    let mut types = BTreeMap::new();
    for p in positions {
        *cells.entry((p.col, p.row)).or_insert(0usize) += 1;
        *types.entry(&p.id).or_insert(0usize) += 1;
    }
    let mut rows = Vec::new();
    let mut targets = Vec::new();
    for p in positions {
        let at = (p.col, p.row);
        let existing = anchors.get(&at).copied().unwrap_or(0);
        let choices = examples
            .get(p.id.as_str())
            .map(Vec::as_slice)
            .unwrap_or_default();
        let reason =
            if p.col < 0 || p.row < 0 || p.col as usize >= width || p.row as usize >= height {
                "越界"
            } else if cells[&at] > 1 {
                "同批重合"
            } else if existing > 0 {
                "已有对象"
            } else if !allowed(&p.id) {
                "目录外"
            } else if types[&p.id] > 1 && single(&p.id) {
                "仅单个"
            } else if types[&p.id] > 16 {
                "同类超过 16 个"
            } else if choices.is_empty() {
                "本档无同类固定样本"
            } else if positions.len() > 512 {
                "整组超过 512 个"
            } else {
                ""
            };
        let mut item = json!({"id":p.id,"col":p.col,"row":p.row,"existing":existing,"examples":choices.len(),"reason":reason});
        if reason.is_empty() {
            // A stable reference for byte-level rehearsal, never a source of
            // state for a real spawn. Keep the chosen serial visible.
            let serial = choices[0];
            item["sample"] = json!(serial);
            item["trial_index"] = json!(targets.len());
            targets.push(trials::Target {
                serial,
                col: p.col as usize,
                row: p.row as usize,
            });
        }
        rows.push(item);
    }
    let proof = if targets.is_empty() {
        None
    } else {
        Some(trials::rehearse(raw, &targets))
    };
    let mut result = json!({"rows":rows,"count":positions.len(),"candidates":targets.len(),
        "skipped":positions.len()-targets.len(),"preserved":table.objects.len(),
        "inserted":0,"verified":false,"executed":false,"reference_sha256":digest(raw)});
    if let Some(trial) = proof {
        match trial {
            Ok(proof) => {
                if proof.restored_sha256 != result["reference_sha256"]
                    || proof.original != table.objects.len()
                    || proof.tiles != width * height
                    || proof.inserted != targets.len()
                {
                    return Err("落点组与整档演练不一致".into());
                }
                result["inserted"] = json!(proof.inserted);
                result["verified"] = json!(true);
                result["proof"] = json!(proof);
            }
            Err(e) => result["error"] = json!(e),
        }
    }
    Ok(result)
}

pub(crate) fn template(
    raw: &[u8],
    table: &Observation,
    width: usize,
    height: usize,
    refs: &Value,
) -> Result<Value> {
    let positions = refs
        .as_array()
        .ok_or("没有已确认的模板对象")?
        .iter()
        .map(|v| -> Result<Point> {
            let coord = |k: &str| {
                v[k].as_u64()
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or("模板对象坐标无效")
            };
            Ok(Point {
                id: v["id"].as_str().ok_or("缺少模板对象类型")?.to_owned(),
                col: coord("col")?,
                row: coord("row")?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    project(raw, table, width, height, &positions)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(crate) fn plan_saved_objects(source: Selected, batch: Option<Batch>) -> Value {
    (||->Result<Value>{
        let roots=crate::save_roots();
        let raw=source.read(&roots)?;
        let (map,table)=save_objects::decode(&raw)?;
        let mut out=json!({"ok":true,"read_only":true,"live":false,"executed":false,"source_sha256":source.sha256,
            "width":map.width,"height":map.height,"existing":table.objects.len()});
        if let Some(b)=batch{
            out["plan"]=b.trial(&raw,&table,map.width,map.height)?;
        }else{
            let mut types=catalog();
            for t in &mut types{
                t["examples"]=json!(table.objects.iter().filter(|o|o.anchor().is_some()&&t["id"]==o.id).count());
            }
            out["types"]=json!(types);
        }
        if source.read(&roots)?!=raw{return Err("存档已变化，请重新读取".into())}
        Ok(out)
    })().unwrap_or_else(|error|json!({"ok":false,"error":error,"read_only":true,"executed":false}))
}

#[cfg(test)]
mod tests;
