//! Local plans only. A queued preset is consumed after the XML write succeeds.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) mod copy;
pub(crate) mod rehearsal;

const LIMIT: usize = 100;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    version: u32,
    keys: Vec<String>,
}

struct Queue {
    path: PathBuf,
    _lock: File,
    keys: Vec<String>,
}

fn validate(keys: &[String]) -> Result<(), String> {
    if keys.len() > LIMIT {
        return Err(format!("队列最多保存 {LIMIT} 项"));
    }
    let catalog = super::get_pandora_events();
    let events = catalog["events"].as_array().ok_or("无法核对事件目录")?;
    if keys.iter().any(|key| {
        !events
            .iter()
            .any(|row| row["key"].as_str() == Some(key.as_str()))
    }) {
        return Err("队列包含无法识别的事件，请核对本地记录".into());
    }
    Ok(())
}

impl Queue {
    fn open(path: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(path.parent().ok_or("找不到队列目录")?).map_err(|e| e.to_string())?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock()
            .map_err(|_| "队列正被其他窗口使用，请稍后刷新")?;
        let keys = Self::read(&path)?;
        Ok(Self {
            path,
            _lock: lock,
            keys,
        })
    }

    fn read(path: &Path) -> Result<Vec<String>, String> {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(e.to_string()),
        };
        let plan: Plan =
            serde_json::from_slice(&bytes).map_err(|_| "本地事件队列损坏，已保留原文件")?;
        if plan.version != 1 {
            return Err("不支持此版本的事件队列".into());
        }
        validate(&plan.keys)?;
        Ok(plan.keys)
    }

    fn check(&self, expected: &[String]) -> Result<(), String> {
        if self.keys != expected {
            return Err("队列已有变化，请刷新后重试".into());
        }
        Ok(())
    }

    fn replace(&mut self, expected: &[String], keys: Vec<String>) -> Result<(), String> {
        self.check(expected)?;
        validate(&keys)?;
        let bytes = serde_json::to_vec(&Plan {
            version: 1,
            keys: keys.clone(),
        })
        .map_err(|e| e.to_string())?;
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        let written = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        let result = (|| {
            written.map_err(|e| e.to_string())?;
            if Self::read(&self.path)? != expected {
                return Err("本地队列已变化，请刷新".to_string());
            }
            fs::rename(&temp, &self.path).map_err(|e| e.to_string())
        })();
        if let Err(error) = result {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
        if Self::read(&self.path)? != keys {
            return Err("队列回读不一致，请刷新确认".into());
        }
        self.keys = keys;
        Ok(())
    }

    fn dispatch(&mut self, expected: &[String], key: &str, apply: impl FnOnce() -> Value) -> Value {
        if let Err(error) = self.check(expected) {
            return json!({"ok":false,"error":error});
        }
        if self.keys.first().map(String::as_str) != Some(key) {
            return json!({"ok":false,"error":"所选事件不是队首，请刷新队列"});
        }
        let mut result = apply();
        if result["ok"] == true {
            match self.replace(expected, expected[1..].to_vec()) {
                Ok(()) => result["queue"] = json!(self.keys),
                Err(error) => {
                    result["queue_error"] = json!(error);
                    result["message"] =
                        json!("预设已写入。队列更新未确认，请刷新核对，勿重复设置。");
                }
            }
        }
        result
    }
}

fn queue_path() -> Result<PathBuf, String> {
    Ok(super::config_path()
        .ok_or("找不到本地配置目录")?
        .with_file_name("pandora_queue_v1.json"))
}

fn open_queue() -> Result<Queue, String> {
    Queue::open(queue_path()?)
}

fn validate_apply_request(
    expected_pid: Option<u32>,
    expected_world_session: Option<&str>,
) -> Result<(), String> {
    super::portal_director::validate_event_request_session(expected_pid, expected_world_session)
        .map(|_| ())
}

/// Read the local plan without creating, consuming or locking the user's queue.
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn rehearse_pandora_events(
    event_key: Option<String>,
    expected: Option<Vec<String>>,
) -> Value {
    (|| {
        let (keys, queue) = match (event_key, expected) {
            (Some(key), None) => (vec![key], None),
            (None, Some(keys)) => (keys, Some(queue_path()?)),
            _ => return Err("请选择单个事件或本地队列".to_string()),
        };
        // The rehearsal and XML export must use the same file selection,
        // including a directory pinned while another installation is running.
        let root = super::local_data::file_root();
        let report = rehearsal::review(root.as_deref(), queue.as_deref(), &keys)?;
        if super::local_data::file_root() != root {
            return Err("演练期间本地目录已变化，请重新核对".into());
        }
        Ok(report)
    })()
    .unwrap_or_else(|error| json!({"ok":false,"read_only":true,"error":error}))
}

#[tauri::command]
pub(super) fn get_pandora_queue() -> Value {
    match open_queue() {
        Ok(queue) => json!({"ok":true,"keys":queue.keys,"limit":LIMIT}),
        Err(error) => json!({"ok":false,"error":error}),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub(super) fn save_pandora_queue(expected: Vec<String>, keys: Vec<String>) -> Value {
    match open_queue().and_then(|mut queue| {
        queue.replace(&expected, keys)?;
        Ok(queue.keys)
    }) {
        Ok(keys) => json!({"ok":true,"keys":keys,"limit":LIMIT}),
        Err(error) => json!({"ok":false,"error":error}),
    }
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn apply_pandora_queue_head(
    expected: Vec<String>,
    event_key: String,
    expected_pid: Option<u32>,
    expected_world_session: Option<String>,
    expected_round: Option<crate::pandora_timer::runtime::Countdown>,
) -> Value {
    if let Err(error) = validate_apply_request(expected_pid, expected_world_session.as_deref()) {
        return json!({"ok":false,"error":error});
    }
    match open_queue() {
        Ok(mut queue) => queue.dispatch(&expected, &event_key, || {
            super::force_pandora_event(
                event_key.clone(),
                expected_pid,
                expected_world_session.clone(),
                expected_round,
            )
        }),
        Err(error) => json!({"ok":false,"error":error}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_order_checks_lock_and_rejects_invalid_or_stale_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.json");
        let keys = vec![
            "miner_luck#2".into(),
            "miner_luck".into(),
            "miner_luck#2".into(),
        ];
        let mut queue = Queue::open(path.clone()).unwrap();
        assert!(Queue::open(path.clone()).is_err());
        queue.replace(&[], keys.clone()).unwrap();
        assert!(queue.replace(&[], vec![]).is_err());
        assert!(queue.replace(&keys, vec!["miner_luck#3".into()]).is_err());
        assert!(queue
            .replace(&keys, vec!["evil_nest".into(); LIMIT + 1])
            .is_err());
        drop(queue);
        let mut queue = Queue::open(path).unwrap();
        assert_eq!(queue.keys, keys);
        queue.replace(&keys, vec![]).unwrap();
        assert!(queue.keys.is_empty());
    }

    #[test]
    fn queue_apply_requires_the_event_snapshot_before_opening_queue() {
        let token = "b".repeat(64);
        assert!(validate_apply_request(Some(789), None).is_err());
        assert!(validate_apply_request(None, Some(&token)).is_err());
        assert!(validate_apply_request(Some(789), Some("stale")).is_err());
        assert!(validate_apply_request(Some(789), Some(&token)).is_ok());
    }

    #[test]
    fn dispatch_consumes_one_only_after_confirmed_file_change() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::open(path.clone()).unwrap();
        let keys = vec!["miner_luck#2".into(), "miner_luck#2".into()];
        queue.replace(&[], keys.clone()).unwrap();
        assert_eq!(queue.dispatch(&[], &keys[0], || panic!())["ok"], false);
        assert_eq!(
            queue.dispatch(&keys, "miner_luck", || panic!())["ok"],
            false
        );
        assert_eq!(
            queue.dispatch(&keys, &keys[0], || json!({"ok":false}))["ok"],
            false
        );
        assert_eq!(Queue::read(&path).unwrap(), keys);
        let xml = dir.path().join("events.xml");
        let journal = dir.path().join("backup.json");
        let original = super::super::embedded_catalogs()["pandora_events"]
            .as_str()
            .unwrap();
        fs::write(&xml, original).unwrap();
        let result = queue.dispatch(&keys, &keys[0], || {
            crate::pandora_file::apply(&xml, &journal, &keys[0]).unwrap();
            json!({"ok":true})
        });
        assert_eq!(result["queue"], json!([keys[0]]));
        assert_eq!(
            crate::pandora_file::inspect(&journal).unwrap(),
            ("active", Some(keys[0].clone()))
        );
        assert_eq!(Queue::read(&path).unwrap(), keys[1..]);
        assert!(crate::pandora_file::restore(&journal).unwrap());
        assert_eq!(fs::read_to_string(xml).unwrap(), original);
    }

    #[test]
    fn interrupted_save_preserves_external_change_and_reports_applied_preset() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("queue.json");
        let mut queue = Queue::open(path.clone()).unwrap();
        let keys = vec!["miner_luck".into()];
        queue.replace(&[], keys.clone()).unwrap();
        let result = queue.dispatch(&keys, &keys[0], || {
            fs::write(&path, b"bad").unwrap();
            json!({"ok":true})
        });
        assert_eq!(result["ok"], true);
        assert!(result["queue_error"].is_string());
        drop(queue);
        assert!(Queue::open(path.clone()).is_err());
        assert_eq!(fs::read(path).unwrap(), b"bad");
    }
}
