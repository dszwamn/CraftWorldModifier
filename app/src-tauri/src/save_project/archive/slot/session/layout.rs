//! An independent object layout is not a game world. Store an ordered list
//! of anchors, with a reference to the exact original for each new position.
//! The native trial checks the full file in memory and discards its dummy IDs.
use super::*;
use ctw_structure::{
    object_plan::{archive::compare_anchors, project_records, Action, Anchor, Area},
    save_objects::{
        self,
        trials::{rehearse, Target},
    },
};
use std::collections::BTreeMap;

pub(super) const FORMAT: &str = "ctw-object-layout/1";
pub(super) const FILE: &str = "objects.json";

#[derive(Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum Selection {
    Copy {
        serials: Vec<u32>,
        left: usize,
        top: usize,
    },
    Batch {
        batch: crate::object_layout::Batch,
    },
    Template {
        template: Value,
    },
}

impl Selection {
    pub(super) fn read(doc: &Value) -> Result<Self> {
        let s: Self = serde_json::from_value(doc["selection"].clone()).map_err(|_| BAD)?;
        match &s {
            Self::Copy { serials, left, top } => {
                if !(1..=512).contains(&serials.len())
                    || *left >= 1000
                    || *top >= 1000
                    || serials.iter().collect::<BTreeSet<_>>().len() != serials.len()
                {
                    return Err(BAD.into());
                }
            }
            Self::Batch { batch } => {
                batch.points()?;
            }
            Self::Template { template } => {
                if !template.is_object()
                    || template["format"] != "ctw-map-copy/1"
                    || template["source_sha256"] != doc["source_sha256"]
                    || template["file"] != doc["file"]
                    || !template["candidate_sha256"].as_str().is_some_and(hash)
                    || !template["placement_sources"]
                        .as_array()
                        .is_some_and(|v| !v.is_empty())
                {
                    return Err(BAD.into());
                }
            }
        }
        Ok(s)
    }
    pub(super) fn title(&self) -> String {
        match self {
            Self::Copy { serials, .. } => format!("复制布局 · {} 个落点", serials.len()),
            Self::Batch { batch } => format!("批量排布 · 计划 {} 个", batch.count()),
            Self::Template { .. } => "模板布局 · 本次放置".into(),
        }
    }
    fn kind(&self) -> &'static str {
        match self {
            Self::Copy { .. } => "copy",
            Self::Batch { .. } => "batch",
            Self::Template { .. } => "template",
        }
    }
}

struct Points {
    indices: Vec<usize>,
    copies: Vec<Anchor>,
    proof: Value,
    skipped: Vec<Value>,
    reference: Value,
}

impl Points {
    fn from_trial(plan: Value, revision: &str, before: &[Anchor], serials: &[u32]) -> Result<Self> {
        if plan["verified"] != true
            || plan["layout_revision"] != revision
            || !hash(revision)
            || plan["executed"] != false
            || plan["proof"]["restored_sha256"] != plan["reference_sha256"]
        {
            return Err("排布、样本或模板已变化，请重新演练".into());
        }
        let mut result = Self {
            indices: Vec::new(),
            copies: Vec::new(),
            proof: plan["proof"].clone(),
            skipped: Vec::new(),
            reference: plan["reference_sha256"].clone(),
        };
        let refs = serials
            .iter()
            .enumerate()
            .map(|(i, &id)| (id, i))
            .collect::<BTreeMap<_, _>>();
        for row in plan["rows"].as_array().ok_or(BAD)? {
            if row["reason"] != "" {
                result.skipped.push(row.clone());
                continue;
            }
            let n = result.indices.len();
            if row["trial_index"] != n {
                return Err(BAD.into());
            }
            let point = &result.proof["positions"][n];
            let serial = serde_json::from_value::<u32>(row["sample"].clone()).map_err(|_| BAD)?;
            let index = *refs.get(&serial).ok_or(BAD)?;
            if row["id"] != before[index].id
                || point["serial"] != serial
                || point["col"] != row["col"]
                || point["row"] != row["row"]
            {
                return Err(BAD.into());
            }
            result.indices.push(index);
            result.copies.push(Anchor {
                id: before[index].id.clone(),
                col: serde_json::from_value(row["col"].clone()).map_err(|_| BAD)?,
                row: serde_json::from_value(row["row"].clone()).map_err(|_| BAD)?,
            });
        }
        if plan["inserted"] != result.indices.len() || plan["skipped"] != result.skipped.len() {
            return Err(BAD.into());
        }
        Ok(result)
    }
}

pub(super) struct Layout {
    pub(super) doc: Value,
    pub(super) before: Vec<u8>,
    pub(super) after: Vec<u8>,
    pub(super) details: Value,
    pub(super) targets: Vec<Target>,
    area: Area,
    origins: Vec<Anchor>,
    expected: Vec<Anchor>,
    records: save_objects::Observation,
    world: u32,
}

impl Layout {
    pub(super) fn build(
        raw: &[u8],
        name: &str,
        selection: Selection,
        revision: &str,
    ) -> Result<Self> {
        let (map, table) = save_objects::decode(raw)?;
        let hash = digest(raw);
        let (serials, before): (Vec<u32>, Vec<Anchor>) = table
            .objects
            .iter()
            .filter_map(|o| o.anchor().map(|a| (o.serial, a)))
            .unzip();
        let points = match &selection {
            Selection::Copy {
                serials: wanted,
                left,
                top,
            } => {
                let ids = wanted.iter().copied().collect::<BTreeSet<_>>();
                let indices = serials
                    .iter()
                    .enumerate()
                    .filter_map(|(i, id)| ids.contains(id).then_some(i))
                    .collect::<Vec<_>>();
                if indices
                    .iter()
                    .map(|&i| serials[i])
                    .ne(wanted.iter().copied())
                {
                    return Err("原记录顺序不同、重复、移动或已离开地图".into());
                }
                let projection = project_records(
                    map.width,
                    map.height,
                    &before,
                    &indices,
                    Action::Copy {
                        left: *left,
                        top: *top,
                    },
                )?;
                let targets = wanted
                    .iter()
                    .zip(&projection.copies)
                    .map(|(&serial, a)| Target {
                        serial,
                        col: a.col,
                        row: a.row,
                    })
                    .collect::<Vec<_>>();
                let check = rehearse(raw, &targets)?;
                if check.restored_sha256 != hash
                    || crate::save_structures::generation::layout_revision(
                        &hash, wanted, *left, *top, &check,
                    )? != revision
                {
                    return Err("复制来源、落点或整档还原结果已变化，请重新演练".into());
                }
                Points {
                    indices,
                    copies: projection.copies,
                    proof: json!(check),
                    skipped: vec![],
                    reference: json!(hash),
                }
            }
            Selection::Batch { batch } => {
                let plan = batch.trial(raw, &table, map.width, map.height)?;
                Points::from_trial(plan, revision, &before, &serials)?
            }
            Selection::Template { template } => {
                if encode(template)?.len() > MAX_PLAN {
                    return Err("模板方案过大".into());
                }
                let plan = crate::map_copy::template::replay_layout(raw, name, &table, template)?;
                Points::from_trial(plan, revision, &before, &serials)?
            }
        };
        let Points {
            indices,
            copies,
            proof,
            skipped,
            reference,
        } = points;
        let positions = proof["positions"].as_array().ok_or(BAD)?;
        if !(1..=512).contains(&indices.len())
            || positions.len() != indices.len()
            || copies.len() != indices.len()
            || proof["inserted"] != indices.len()
            || proof["original"] != table.objects.len()
            || proof["tiles"] != map.width * map.height
            || reference != proof["restored_sha256"]
        {
            return Err(BAD.into());
        }
        let origins = indices
            .iter()
            .map(|&i| before[i].clone())
            .collect::<Vec<_>>();
        let unique = indices.iter().copied().collect::<BTreeSet<_>>();
        let occupied = origins
            .iter()
            .map(|a| (a.col, a.row))
            .collect::<BTreeSet<_>>();
        let shared = before
            .iter()
            .enumerate()
            .filter(|(i, a)| !unique.contains(i) && occupied.contains(&(a.col, a.row)))
            .count();
        let area = Area {
            left: origins.iter().map(|a| a.col).min().ok_or(BAD)?,
            top: origins.iter().map(|a| a.row).min().ok_or(BAD)?,
            right: origins.iter().map(|a| a.col).max().ok_or(BAD)?,
            bottom: origins.iter().map(|a| a.row).max().ok_or(BAD)?,
        };
        let rows = origins
            .iter()
            .zip(&copies)
            .zip(positions)
            .zip(&indices)
            .map(|(((a, b), p), idx)| {
                json!({"name":crate::save_structures::title(&a.id),"id":a.id,"record":idx,
                   "from":[a.col,a.row],"to":[b.col,b.row],"position":p})
            })
            .collect::<Vec<_>>();
        let count = before.len();
        let image = |anchors: &[Anchor], sources: &[usize]| {
            encode(&json!({
                "format":FORMAT,"source_sha256":hash,"width":map.width,"height":map.height,
                "original_count":count,"anchors":anchors,"copied_from":sources
            }))
        };
        let base = image(&before, &[])?;
        let targets = indices
            .iter()
            .zip(&copies)
            .map(|(&index, a)| Target {
                serial: serials[index],
                col: a.col,
                row: a.row,
            })
            .collect();
        let mut expected = before;
        expected.extend(copies);
        let after = image(&expected, &indices)?;
        let doc = json!({"format":FORMAT,"file":name,"source_sha256":hash,
            "selection":selection,"revision":revision,"copy_sha256":digest(&after)});
        let moving = table.objects.iter().filter(|o| o.moving()).count();
        let details = json!({"width":map.width,"height":map.height,"fixed":count,
            "moving":moving,"outside":table.objects.len()-count-moving,
            "total":proof["original"],"shared":shared,"linked":proof["linked"],
            "quests":proof["quests"],"residents":proof["residents"],"rows":rows,
            "kind":selection.kind(),"skipped":skipped,"reference_sha256":reference,
            "batch":doc["selection"]["batch"],"placement":doc["selection"]["template"]["placement_sources"].as_array().and_then(|a|a.last())});
        Ok(Self {
            doc,
            before: base,
            after,
            details,
            targets,
            area,
            origins,
            expected,
            records: table,
            world: crate::read_u32_at(raw, 4).ok_or(BAD)?,
        })
    }
    pub(super) fn compare(&self, file: &[u8]) -> Result<Value> {
        if crate::read_u32_at(file, 4) != Some(self.world) {
            return Err("请选择与原档对应的同一世界文件".into());
        }
        crate::save_tables::check(file, None)?;
        let (map, table) = save_objects::decode(file)?;
        if self.details["width"] != map.width || self.details["height"] != map.height {
            return Err("地图尺寸不一致，无法核对复制落点".into());
        }
        let actual = table
            .objects
            .iter()
            .filter_map(|o| o.anchor())
            .collect::<Vec<_>>();
        let moving = table.objects.iter().filter(|o| o.moving()).count();
        let (before, copies) = self
            .expected
            .split_at(self.expected.len() - self.origins.len());
        let check = compare_anchors(
            before,
            self.area,
            &self.origins,
            copies,
            &self.expected,
            &actual,
        );
        // Position counts cannot reveal a substituted original. Keep file-local
        // serials and report marker changes without exposing the marker bytes.
        let changes = crate::save_structures::changes(&self.records, &table);
        let serials = |t: &save_objects::Observation| {
            t.objects
                .iter()
                .filter(|o| o.on_map && !o.moving())
                .map(|o| o.serial)
                .collect::<Vec<_>>()
        };
        let names = check
            .rows
            .iter()
            .map(|row| row.anchor.id.as_str())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|id| (id, crate::save_structures::title(id)))
            .collect::<std::collections::BTreeMap<_, _>>();
        Ok(json!({"sha256":digest(file),"same_world_confirmed":false,
            "same_instances_confirmed":false,"width":map.width,"height":map.height,
            "area":self.area,"before":before.len(),"actual":actual.len(),"projected":self.expected.len(),
            "original_serials":serials(&self.records),"actual_serials":serials(&table),"changes":changes,
            "total":table.objects.len(),"moving":moving,"outside":table.objects.len()-actual.len()-moving,
            "original_anchors":before,"actual_anchors":actual,"check":check,"names":names}))
    }

    pub(super) fn replay(raw: &[u8], meta: &Manifest) -> Result<Self> {
        let doc = &meta.project;
        let r = Self::build(
            raw,
            &meta.file,
            Selection::read(doc)?,
            doc["revision"].as_str().ok_or(BAD)?,
        )?;
        if doc != &r.doc {
            return Err(BAD.into());
        }
        Ok(r)
    }
}
