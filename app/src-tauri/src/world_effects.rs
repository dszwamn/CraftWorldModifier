//! Version-specific locations for the existing single-player effects.
//! Only the registered Steam image uses this profile. Validate surrounding
//! code as well as the on/off value, so a coincidental one-byte match is
//! never sufficient. No fallback search while playing.
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
use serde_json::{json, Value};
use std::sync::Mutex;

pub(crate) mod visibility;

static EFFECTS: Mutex<visibility::Visibility> = Mutex::new(visibility::Visibility::new());
pub(super) type Legacy = (u32, &'static [u8], &'static [u8]);
pub(super) type Effect = (&'static str, &'static str, &'static [Legacy]);
type Result<T> = std::result::Result<T, String>;
const CONTEXT: u32 = 12;
const UNKNOWN: &str = "当前构建的效果位置未核对，未更改";
const MIXED: &str = "同一效果的关联状态不一致，请刷新";
const CHANGED: &str = "世界或进程已变化，请刷新常驻效果";

struct Guard {
    rva: u32,
    // Bit i masks a relocation or the effect's own toggle value.
    skip: u32,
    digest: &'static str,
}

fn guards(key: &str) -> &'static [Guard] {
    match key {
        "infinite_items" => &[Guard {
            rva: 0x886bc8,
            skip: 0x1000,
            digest: "62bd76b418aa95c62be18b259a5eddd508f53626a15394636513543f21497ebd",
        }],
        "mega_xp" => &[Guard {
            rva: 0x33a1fb,
            skip: 0x1000,
            digest: "0fec9c8642796c9f230dbb59f6622c73aa92cbf79a958bb04aff170898a70b64",
        }],
        "portal_mana" => &[Guard {
            rva: 0x5f1bc7,
            skip: 0x1078,
            digest: "a3fd6115cd9460305aede199630f623454c6c74f649d93e7320f42ac75cc1296",
        }],
        "infinite_health" => &[Guard {
            rva: 0x8707a6,
            skip: 0x3f000,
            digest: "d2b752e2b4b1d939b927bbe1837f5de548e42bd16b24abc7f64f555acd13411e",
        }],
        "instant_tech" => &[Guard {
            rva: 0x69d77d,
            skip: 0x3078,
            digest: "a1eb8e92099debf0f06210a3172cbfbab471f716678fa4be58d9fcd41b255710",
        }],
        "no_hunger" => &[Guard {
            rva: 0x8706ac,
            skip: 0x13c0,
            digest: "ba2834bf53bb05850fd751bdc8f6fe62614c275d84a57db417e64bcc8971bf69",
        }],
        "infinite_mana" => &[Guard {
            rva: 0x46081d,
            skip: 0x3c1000,
            digest: "20bdea7d45eb6d08bd8c31ad1c291d96f88f58a71a11abd473d1059a83a139b0",
        }],
        "fast_climb" => &[
            Guard {
                rva: 0x861661,
                skip: 0x18011e0,
                digest: "b23b4ca74cdae9d2c4a0dd574bb729f6ef90cba97b92e758a76c563d58a3a4b1",
            },
            Guard {
                rva: 0x861673,
                skip: 0x11e0,
                digest: "a01ffe049f4992e236c03a54e55b808c58437d16b115f4f1803f994d0ad646d5",
            },
        ],
        _ => &[],
    }
}

struct Site {
    address: u32,
    off: &'static [u8],
    on: &'static [u8],
    guard: Option<&'static Guard>,
}
impl Site {
    fn state(&self, m: &impl MemorySource) -> Result<bool> {
        let size = self.off.len();
        let value = if let Some(g) = self.guard {
            let from = self.address.checked_sub(CONTEXT).ok_or(UNKNOWN)?;
            let bytes = m
                .read(from, 2 * CONTEXT as usize + size)
                .map_err(|_| UNKNOWN)?;
            if bytes.len() != 2 * CONTEXT as usize + size || bytes.len() > 32 {
                return Err(UNKNOWN.into());
            }
            let mut normalized = bytes.clone();
            for (i, b) in normalized.iter_mut().enumerate() {
                if g.skip & (1 << i) != 0 {
                    *b = 0;
                }
            }
            if crate::save_snapshots::digest(&normalized) != g.digest {
                return Err(UNKNOWN.into());
            }
            bytes[CONTEXT as usize..CONTEXT as usize + size].to_vec()
        } else {
            m.read(self.address, size).map_err(|_| UNKNOWN)?
        };
        if value == self.off {
            Ok(false)
        } else if value == self.on {
            Ok(true)
        } else {
            Err(UNKNOWN.into())
        }
    }
    fn value(&self, on: bool) -> &'static [u8] {
        if on {
            self.on
        } else {
            self.off
        }
    }
}

fn resolve(base: u32, build: Option<u32>, e: Effect) -> Result<Vec<Site>> {
    let (key, _, rules) = e;
    let current = build == Some(STEAM_27594712);
    let checked = guards(key);
    if rules.is_empty() || current && checked.len() != rules.len() {
        return Err(UNKNOWN.into());
    }
    if key == "fast_climb" && current && checked[0].rva.checked_add(18) != Some(checked[1].rva) {
        return Err(MIXED.into());
    }
    rules
        .iter()
        .enumerate()
        .map(|(index, &(legacy, off, on))| {
            if off.is_empty() || off.len() != on.len() || off == on {
                return Err(UNKNOWN.into());
            }
            let guard = current.then(|| &checked[index]);
            let rva = guard.map_or(legacy, |g| g.rva);
            Ok(Site {
                address: base.checked_add(rva).ok_or(UNKNOWN)?,
                off,
                on,
                guard,
            })
        })
        .collect()
}

fn state(m: &impl MemorySource, sites: &[Site]) -> Result<bool> {
    let (first, others) = sites.split_first().ok_or(UNKNOWN)?;
    let enabled = first.state(m)?;
    for site in others {
        if site.state(m)? != enabled {
            return Err(MIXED.into());
        }
    }
    Ok(enabled)
}

fn transaction<M: MemorySource>(
    memory: &mut M,
    sites: &[Site],
    enabled: bool,
    mut flush: impl FnMut(&M, &Site) -> Result<()>,
) -> Result<usize> {
    let previous = state(memory, sites)?;
    if previous == enabled {
        return Ok(0);
    }
    let mut attempted = 0;
    let update = (|| -> Result<()> {
        for site in sites {
            attempted += 1;
            memory
                .write(site.address, site.value(enabled))
                .map_err(|_| "效果写入失败")?;
            flush(memory, site)?;
        }
        if state(memory, sites)? != enabled {
            return Err("效果读回不一致".into());
        }
        Ok(())
    })();
    if let Err(error) = update {
        let mut cache_ok = true;
        for site in sites[..attempted].iter().rev() {
            if memory.read(site.address, site.off.len()).as_deref() != Ok(site.value(previous)) {
                let _ = memory.write(site.address, site.value(previous));
                cache_ok &= flush(memory, site).is_ok();
            }
        }
        return Err(if cache_ok && state(memory, sites) == Ok(previous) {
            format!("{error}，已核对恢复原状态")
        } else {
            format!("{error}，恢复未确认，请先核对游戏")
        });
    }
    Ok(attempted)
}

pub(super) fn catalog() -> Value {
    let Ok(mut light) = EFFECTS.lock() else {
        return json!({"ok":false,"error":"效果状态不可用"});
    };
    let mut p = match LiveProcess::attach(crate::GAME_EXE) {
        Ok(p) => p,
        Err(e) => return json!({"ok":false,"error":e.to_string()}),
    };
    let build = p.read_only_build();
    let world = crate::world_session::source(&mut p);
    let mut features = Vec::new();
    for e in crate::OTHER_FEATURE_PATCHES {
        let (key, name, rules) = e;
        let result = if key == visibility::KEY {
            light.status(&p)
        } else {
            resolve(p.base, build, e).and_then(|sites| state(&p, &sites))
        };
        let (status, note) = match result {
            Ok(true) => ("on", "已开启".to_owned()),
            Ok(false) => ("off", "已关闭".to_owned()),
            Err(message) => ("unknown", message),
        };
        features.push(
            json!({"key":key,"name":name,"status":status,"patch_count":rules.len(),"note":note,"temporary":key == visibility::KEY}),
        );
    }
    if world != crate::world_session::source(&mut p) {
        return json!({"ok":false,"error":CHANGED});
    }
    json!({"ok":true,"pid":p.pid,"build":build,"world_session":world,
        "writable":world.is_some()&&ctw_memory::supports_steam_write(build),
        "count":features.len(),"patched":features.iter().filter(|f|f["status"]=="on").count(),
        "features":features})
}

pub(super) fn refresh() -> Value {
    let mut result = catalog();
    let Some(rows) = result["features"].as_array() else {
        return result;
    };
    let (resolved, unresolved): (Vec<_>, Vec<_>) = rows
        .iter()
        .map(|row| {
            json!({"key":row["key"],"name":row["name"],"state":row["status"],
                          "patches":row["patch_count"],"reason":row["note"]})
        })
        .partition(|row| row["state"] != "unknown");
    result["resolved_count"] = resolved.len().into();
    result["unresolved_count"] = unresolved.len().into();
    result["resolved"] = resolved.into();
    result["unresolved"] = unresolved.into();
    result
}

pub(super) fn toggle(
    key: String,
    enabled: bool,
    pid: Option<u32>,
    session: Option<String>,
) -> Result<Value> {
    let mut light = EFFECTS
        .try_lock()
        .map_err(|_| "常驻效果正在处理，请稍后重试")?;
    let e = crate::OTHER_FEATURE_PATCHES
        .into_iter()
        .find(|e| e.0.eq_ignore_ascii_case(key.trim()))
        .ok_or("没有这项常驻效果")?;
    let owner = crate::world_session::World::new(pid.ok_or(CHANGED)?, session.ok_or(CHANGED)?)?;
    let (changed, count) = if e.0 == visibility::KEY {
        (light.toggle(&owner, enabled)?, 1)
    } else {
        let mut process = owner.open()?;
        let sites = resolve(process.base, process.read_only_build(), e)?;
        state(&process, &sites)?;
        let changed = {
            let _pause = process.suspend().map_err(|e| e.to_string())?;
            owner.check(&mut process)?;
            transaction(&mut process, &sites, enabled, |p, s| {
                p.flush_instruction_cache(s.address, s.off.len())
                    .map_err(|e| e.to_string())
            })?
        };
        owner.check(&mut process)?;
        (changed, sites.len())
    };
    if changed != 0 {
        crate::push_history(
            "patch",
            format!("常驻效果 {}", e.1),
            if enabled { "off" } else { "on" }.to_owned(),
            if enabled { "on" } else { "off" }.to_owned(),
            None,
            None,
        );
    }
    Ok(
        json!({"ok":true,"key":e.0,"name":e.1,"pid":owner.pid,"world_session":owner.token,
        "enabled":enabled,"changed":changed,"sites":count,"verified":true,"temporary":e.0 == visibility::KEY}),
    )
}

#[cfg(test)]
mod tests;
