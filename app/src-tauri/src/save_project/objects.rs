//! Replay one manual removal document from the exact same source. It never
//! derives a selection from a rectangle, an object type or a room pattern.
use super::{digest, json, save_map, Merge, Result, Value};
use crate::save_structures::plan::{copy::unchanged, removal_serials};
use ctw_structure::save_objects::{self, Observation, RemovalProof};
use std::collections::BTreeMap;

mod records;

pub(super) struct Checked {
    pub(super) map: (save_map::SaveMap, save_map::Environment),
    pub(super) remaining: Observation,
    proof: RemovalProof,
    targets: Vec<Target>,
}

struct Target {
    id: String,
    col: i32,
    row: i32,
    original: Vec<u32>,
    kept: Vec<u32>,
}

impl Checked {
    pub(super) fn apply(
        doc: &Value,
        merged: &mut Merge<'_>,
        map: &(save_map::SaveMap, save_map::Environment),
    ) -> Result<Self> {
        let ids = removal_serials(merged.original, doc)?;
        let data = save_objects::remove_from_project(merged.original, &merged.bytes, &ids)?;
        if data.proof.removed != ids.len()
            || data.proof.restored_sha256 != digest(&merged.bytes)
            || data.bytes.len() + data.proof.removed_bytes != merged.bytes.len()
            || &data.map != map
            || ctw_structure::quest_log::parse(&merged.bytes)?
                != ctw_structure::quest_log::parse(&data.bytes)?
        {
            return Err("对象整合的记录数、图层或回退结果与预览不一致".into());
        }
        for tech in [false, true] {
            unchanged(&merged.bytes, &data.bytes, tech)?;
        }
        let old = save_objects::decode(merged.original)?.1;
        let mut counts = BTreeMap::new();
        for o in old.objects.iter().filter(|o| o.anchor().is_some()) {
            let pair = counts
                .entry((&o.id, o.col, o.row))
                .or_insert_with(|| (Vec::new(), Vec::new()));
            pair.0.push(o.serial);
            if !ids.contains(&o.serial) {
                pair.1.push(o.serial);
            }
        }
        let targets = counts
            .into_iter()
            .filter(|(_, v)| v.0.len() != v.1.len())
            .map(|((id, col, row), (mut original, mut kept))| {
                original.sort_unstable();
                kept.sort_unstable();
                Target {
                    id: id.clone(),
                    col,
                    row,
                    original,
                    kept,
                }
            })
            .collect();
        merged.changed += data.proof.removed_bytes + data.proof.rewritten_bytes;
        merged.bytes = data.bytes;
        Ok(Self {
            map: data.map,
            remaining: data.remaining,
            proof: data.proof,
            targets,
        })
    }

    pub(super) fn info(&self) -> Value {
        json!({"removed":self.proof.removed,"retained":self.proof.retained,
            "same_cell_kept":self.proof.same_cell_kept,"removed_bytes":self.proof.removed_bytes,
            "rewritten_bytes":self.proof.rewritten_bytes,"relocated_links":self.proof.relocated_links,
            "ownership_confirmed":false,"can_delete":false})
    }

    pub(super) fn outcomes(
        &self,
        before: Option<&Observation>,
        after: Option<&Observation>,
    ) -> Vec<Value> {
        records::compare(&self.targets, before.zip(after))
    }
}
