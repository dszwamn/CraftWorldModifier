//! Read-only roster snapshots used exclusively by the named resident arrival flow.
use crate::{read_dwarves, resolve_map_root, save_snapshots::digest};
use serde_json::{json, Value};
use std::{collections::BTreeMap, sync::Mutex};
pub(super) mod arrivals;
type Result<T> = std::result::Result<T, String>;

struct Reading {
    pid: u32,
    world: String,
    signature: String,
    count: usize,
    skipped: usize,
}
fn hash(value: &Value) -> String {
    digest(value.to_string().as_bytes())
}
impl Reading {
    fn read() -> Result<(Self, Vec<crate::DwarfRow>)> {
        let start = resolve_map_root()?;
        let data = read_dwarves();
        if !data.ok {
            return Err(data.error.unwrap_or_else(|| "无法读取居民名单".into()));
        }
        let pid = data.pid.ok_or("无法确认居民来源")?;
        let mut names = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::new();
        for r in &data.dwarves {
            if r.address.is_empty()
                || !seen.insert(&r.address)
                || names
                    .insert(arrivals::identity(r), r.native_name.clone())
                    .is_some()
            {
                return Err("居民名单重复，请重新读取".into());
            }
        }
        if data.count != names.len() {
            return Err("居民数量与名单不符".into());
        }
        if crate::connection_status().pid != Some(pid) || start != resolve_map_root()? {
            return Err("读取期间世界已变化".into());
        }
        let world = hash(&json!([pid, start]));
        let signature = hash(&json!([world, names, data.skipped]));
        Ok((
            Self {
                pid,
                world,
                signature,
                count: data.count,
                skipped: data.skipped,
            },
            data.dwarves,
        ))
    }
}

#[tauri::command(async)]
pub(super) fn get_arrival_roster() -> Value {
    match Reading::read() {
        Ok((obs, _)) => json!({"ok":true,"pid":obs.pid,"count":obs.count,"skipped":obs.skipped,
            "revision":obs.signature,"read_only":true,"applied":false}),
        Err(error) => json!({"ok":false,"error":error,"read_only":true,"applied":false}),
    }
}
