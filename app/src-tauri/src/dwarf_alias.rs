//! Display aliases are local. Never identify a worker by their list position.
//! A different world or identity may offer a previous alias as a suggestion,
//! but it must be explicitly accepted before it is used on the new row.
use crate::{save_snapshots::digest, DwarfRow, MapDimensions};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

type Result<T> = std::result::Result<T, String>;
static LOCAL: Mutex<()> = Mutex::new(());
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Alias {
    native: String,
    gender: i32,
    value: String,
    updated: u64,
}

#[derive(Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    aliases: BTreeMap<String, Alias>,
}

fn path() -> Result<PathBuf> {
    crate::config_path()
        .map(|p| p.with_file_name("dwarf_aliases_v1.json"))
        .ok_or("没有本地配置目录".into())
}

fn clean(raw: &str) -> Result<String> {
    let name = raw.trim();
    if name.chars().count() > 48
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
    {
        return Err("昵称限 48 个字符，不能包含控制字符".into());
    }
    Ok(name.to_owned())
}

fn read(path: &Path) -> Result<Book> {
    let meta = match fs::symlink_metadata(path) {
        Ok(v) => v,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Book::default()),
        Err(e) => return Err(e.to_string()),
    };
    crate::save_snapshots::plain(path, false)?;
    if meta.len() > 4 * 1024 * 1024 {
        return Err("本地昵称文件过大".into());
    }
    let book: Book = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|_| "昵称文件无法读取，已保留原文件")?;
    for (key, v) in &book.aliases {
        if key.len() != 64
            || !key.bytes().all(|c| c.is_ascii_hexdigit())
            || v.value.is_empty()
            || clean(&v.value)? != v.value
            || v.native.trim().is_empty()
        {
            return Err("本地昵称记录无效，已保留原文件".into());
        }
    }
    Ok(book)
}

fn store(path: &Path, original: &Book, next: &Book) -> Result<()> {
    let parent = path.parent().ok_or("没有昵称文件目录")?;
    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    let data = serde_json::to_vec_pretty(next).map_err(|e| e.to_string())?;
    if data.len() > 4 * 1024 * 1024 {
        return Err("本地昵称文件过大".into());
    }
    temp.write_all(&data)
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    if &read(temp.path())? != next {
        return Err("昵称文件回读不一致".into());
    }
    if &read(path)? != original {
        return Err("本地昵称已由其他窗口改动，请刷新".into());
    }
    temp.persist(path).map_err(|e| e.to_string())?;
    if &read(path)? != next {
        return Err("未能确认保存结果，请刷新".into());
    }
    Ok(())
}

fn token(pid: u32, world: MapDimensions, row: &DwarfRow) -> String {
    let (data, root, width, height, w, h) = world;
    digest(
        &serde_json::to_vec(&(
            pid,
            data,
            root,
            width,
            height,
            w.to_bits(),
            h.to_bits(),
            &row.address,
            &row.native_name,
            row.gender_id,
        ))
        .expect("worker identity"),
    )
}
fn decorate(rows: &mut [DwarfRow], pid: u32, world: MapDimensions, book: &Book, legacy: &Value) {
    let mut keys = BTreeSet::new();
    let mut repeated = BTreeSet::new();
    for row in rows.iter() {
        if !keys.insert(&row.address) {
            repeated.insert(row.address.clone());
        }
    }
    for row in rows.iter_mut() {
        if row.native_name.trim().is_empty() || repeated.contains(&row.address) {
            continue;
        }
        let key = token(pid, world, row);
        if let Some(alias) = book
            .aliases
            .get(&key)
            .filter(|a| a.native == row.native_name && a.gender == row.gender_id)
        {
            row.name = alias.value.clone();
        } else {
            let suggested = book
                .aliases
                .values()
                .filter(|a| a.native == row.native_name && a.gender == row.gender_id)
                .max_by_key(|a| a.updated)
                .map(|a| a.value.clone());
            if let Some(value) = suggested {
                row.name_hint = Some(json!({"source":"previous","value":value}));
            } else if let Some(value) = legacy
                .get(row.index.to_string())
                .and_then(Value::as_str)
                .and_then(|s| clean(s).ok())
                .filter(|s| !s.is_empty())
            {
                row.name_hint = Some(json!({"source":"legacy","value":value}));
            }
        }
        row.name_key = Some(key);
    }
}

pub(super) fn apply(rows: &mut [DwarfRow], pid: u32, world: MapDimensions) -> Result<()> {
    let book = read(&path()?)?;
    let legacy = crate::read_config();
    decorate(rows, pid, world, &book, &legacy["dwarf_names"]);
    Ok(())
}

fn change(
    path: &Path,
    rows: &[DwarfRow],
    index: i32,
    key: &str,
    expected: &str,
    raw: &str,
) -> Result<(String, String)> {
    let row = rows
        .iter()
        .find(|r| r.index == index && r.name_key.as_deref() == Some(key))
        .ok_or("所选居民或世界已变化，请重新打开档案")?;
    let mut value = clean(raw)?;
    if value == row.native_name {
        value.clear();
    }
    let before = read(path)?;
    let previous = before
        .aliases
        .get(key)
        .map(|a| a.value.as_str())
        .unwrap_or_default();
    let displayed = if previous.is_empty() {
        &row.native_name
    } else {
        previous
    };
    if displayed != row.name || expected != previous {
        return Err("昵称已更新，请刷新档案后再试".into());
    }
    if !value.is_empty()
        && rows.iter().any(|other| {
            other.name_key.as_deref() != Some(key)
                && [&other.native_name, &other.name]
                    .iter()
                    .any(|s| s.trim().to_lowercase() == value.to_lowercase())
        })
    {
        return Err("该昵称与另一位居民的原名或昵称相同".into());
    }
    if previous != value {
        let mut next = Book {
            aliases: before.aliases.clone(),
        };
        if value.is_empty() {
            next.aliases.remove(key);
        } else {
            next.aliases.insert(
                key.to_owned(),
                Alias {
                    native: row.native_name.clone(),
                    gender: row.gender_id,
                    value: value.clone(),
                    updated: crate::now_ms(),
                },
            );
        }
        store(path, &before, &next)?;
    }
    Ok((previous.to_owned(), value))
}

pub(super) fn update(
    index: i32,
    key: &str,
    expected: &str,
    name: &str,
    record: bool,
) -> Result<Value> {
    if index < 0 || key.len() != 64 || !key.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("缺少居民标识，请重新读取档案".into());
    }
    let _lock = LOCAL.try_lock().map_err(|_| "正在更新本地昵称")?;
    let roster = crate::read_dwarves();
    if !roster.ok || roster.skipped != 0 {
        return Err("当前名单不完整，请刷新后再试".into());
    }
    let (previous, value) = change(&path()?, &roster.dwarves, index, key, expected, name)?;
    if record && previous != value {
        let payload = |from: &str, to: &str| json!({"kind":"name","index":index,"identity":key,"expected":from,"name":to});
        let label = |s: &str| {
            if s.is_empty() {
                "（原名）".to_owned()
            } else {
                s.to_owned()
            }
        };
        crate::push_history(
            "name",
            "本地昵称".into(),
            label(&previous),
            label(&value),
            Some(payload(&value, &previous)),
            Some(payload(&previous, &value)),
        );
    }
    Ok(
        json!({"ok":true,"local_only":true,"pid":roster.pid,"index":index,"identity":key,"local_name":value}),
    )
}
pub(super) fn replay(payload: &Value) -> Result<()> {
    let index = payload["index"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or("昵称记录缺少居民编号")?;
    let text = |k: &str| payload[k].as_str().ok_or("昵称记录缺少原始标识");
    update(
        index,
        text("identity")?,
        text("expected")?,
        text("name")?,
        false,
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORLD: MapDimensions = (15, 19, 230, 100, 1000.0, 2000.0);
    fn worker(index: i32, addr: &str, name: &str) -> DwarfRow {
        DwarfRow {
            hero: None,
            max_satiety: 10.,
            index,
            address: addr.into(),
            name: name.into(),
            native_name: name.into(),
            gender_id: 0,
            kill_count: None,
            x: 1.,
            y: 2.,
            hp: None,
            max_hp: None,
            satiety: None,
            gender: "男".into(),
            name_key: None,
            name_hint: None,
        }
    }
    fn roster(book: &Book) -> Vec<DwarfRow> {
        let mut rows = vec![worker(1, "A", "一"), worker(4, "B", "二")];
        decorate(&mut rows, 12, WORLD, book, &json!({"1":"旧昵称"}));
        rows
    }
    #[test]
    fn nickname_is_not_attached_to_list_index_or_another_world() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("alias.json");
        let rows = roster(&Book::default());
        assert_eq!(rows[0].name, "一");
        assert_eq!(rows[0].name_hint.as_ref().unwrap()["source"], "legacy");
        let key = rows[0].name_key.as_ref().unwrap();
        change(&path, &rows, 1, key, "", "  矿工甲  ").unwrap();
        let book = read(&path).unwrap();
        let rows = roster(&book);
        assert_eq!(rows[0].name, "矿工甲");
        assert!(rows[0].name_hint.is_none());
        let mut reordered = vec![worker(4, "A", "一"), worker(1, "C", "一")];
        decorate(&mut reordered, 12, WORLD, &book, &Value::Null);
        assert_eq!(reordered[0].name, "矿工甲");
        assert_eq!(reordered[1].name, "一");
        assert!(change(&path, &reordered, 1, key, "矿工甲", "错人").is_err());
        for (pid, data, addr, name) in [
            (13, 15, "A", "一"),
            (12, 16, "A", "一"),
            (12, 15, "B", "一"),
            (12, 15, "A", "三"),
        ] {
            let mut world = WORLD;
            world.0 = data;
            let mut next = [worker(1, addr, name)];
            decorate(&mut next, pid, world, &book, &Value::Null);
            assert_eq!(next[0].name, name);
            assert!(change(&path, &next, 1, key, "矿工甲", "错人").is_err());
        }
        let mut duplicates = [worker(1, "A", "一"), worker(4, "A", "一")];
        decorate(&mut duplicates, 12, WORLD, &book, &Value::Null);
        assert!(duplicates.iter().all(|d| d.name_key.is_none()));
        assert!(change(&path, &rows, 1, key, "", "另一个").is_err());
        change(&path, &rows, 1, key, "矿工甲", "").unwrap();
        assert_eq!(read(&path).unwrap(), Book::default());
    }
    #[test]
    fn reject_invalid_or_conflicting_names_and_preserve_damaged_config() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("alias.json");
        let rows = roster(&Book::default());
        let key = rows[0].name_key.as_ref().unwrap();
        for name in ["二", "a\nb", &"名".repeat(49), "a\u{202e}b"] {
            assert!(change(&path, &rows, 1, key, "", name).is_err());
        }
        assert!(!path.exists());
        change(&path, &rows, 1, key, "", "ABC").unwrap();
        let next = roster(&read(&path).unwrap());
        assert!(change(
            &path,
            &next,
            4,
            next[1].name_key.as_ref().unwrap(),
            "",
            "abc"
        )
        .is_err());
        assert!(change(&path, &rows, 1, key, "", "overwritten").is_err());
        fs::write(&path, b"{broken").unwrap();
        assert!(change(&path, &rows, 1, key, "", "other").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"{broken");
        assert!(replay(&json!({"index":1,"name":"stale"})).is_err());
    }
}
