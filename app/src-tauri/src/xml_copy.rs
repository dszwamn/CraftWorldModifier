//! Shared resource-XML boundary. Read only known files and preserve every
//! byte outside explicitly selected numeric fields, including BOM/comments.
use crate::{copy_output, equipment_resources, local_data};
use quick_xml::{events::Event, Reader};
use roxmltree::Document;
use serde_json::{json, Value};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    path::{Path, PathBuf},
};
type Result<T> = std::result::Result<T, String>;

pub(crate) fn files(root: &Path, prefix: &str) -> Result<BTreeMap<String, PathBuf>> {
    let mut result = BTreeMap::new();
    let mut distinct = BTreeSet::new();
    for path in equipment_resources::numbered_files(root, prefix) {
        let relative = path.strip_prefix(root).map_err(|_| "来源不在资源目录内")?;
        if relative
            .components()
            .any(|s| !matches!(s, std::path::Component::Normal(_)))
        {
            return Err("资源相对路径异常".into());
        }
        let name = relative
            .to_str()
            .ok_or("无法读取资源文件名")?
            .replace('\\', "/");
        if name.len() > 768 || !distinct.insert(name.to_lowercase()) {
            return Err("资源文件名过长或重复".into());
        }
        result.insert(name, relative.to_owned());
    }
    if result.is_empty() {
        return Err("当前目录没有可读取的资源 XML".into());
    }
    Ok(result)
}
pub(crate) fn read(root: &Path, relative: &Path, cap: usize) -> Result<Vec<u8>> {
    let path = root.join(relative);
    if !path
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(root.canonicalize().map_err(|e| e.to_string())?)
    {
        return Err("资源文件不在已选目录中".into());
    }
    copy_output::read_limited(root, relative, cap)
}
pub(crate) fn using_root(f: impl FnOnce(&Path) -> Result<Value>) -> Result<Value> {
    let root = local_data::file_root().ok_or("请先在设置中选择游戏目录")?;
    let response = f(&root)?;
    if local_data::file_root().as_ref() != Some(&root) {
        return Err("当前游戏目录已变化，请重新打开副本".into());
    }
    Ok(response)
}
pub(crate) fn reply(result: Result<Value>) -> Value {
    result.unwrap_or_else(|error| json!({"ok":false,"read_only":true,"error":error}))
}
pub(crate) fn view(bytes: &[u8]) -> Result<(usize, Cow<'_, str>)> {
    let raw = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    let offset = bytes.len() - raw.len();
    let text = std::str::from_utf8(raw).map_err(|_| "资源文件不是有效的 UTF-8")?;
    if Document::parse(text).is_ok() {
        return Ok((offset, Cow::Borrowed(text)));
    }
    // One installed mod uses long runs of hyphens in comments. Only mask
    // verified comment bodies. Never treat CDATA, quotes, or text as markup.
    let mut reader = Reader::from_str(text);
    let mut sanitized = raw.to_vec();
    loop {
        match reader.read_event().map_err(|e| e.to_string())? {
            Event::Comment(c) if c.as_bytes().windows(2).any(|s| s == b"--") => {
                let end = (reader.buffer_position() as usize)
                    .checked_sub(3)
                    .ok_or("资源注释末尾异常")?;
                let start = end.checked_sub(c.len()).ok_or("资源注释长度无效")?;
                if start < 4
                    || raw.get(start - 4..start) != Some(b"<!--")
                    || raw.get(start..end) != Some(c.as_bytes())
                    || raw.get(end..end + 3) != Some(b"-->")
                {
                    return Err("资源注释位置无法核对".into());
                }
                sanitized[start..end].fill(b' ');
            }
            Event::Eof => break,
            _ => {}
        }
    }
    let text = String::from_utf8(sanitized).map_err(|e| e.to_string())?;
    Ok((offset, Cow::Owned(text)))
}

pub(crate) fn apply_checked(
    bytes: &[u8],
    mut patches: Vec<(Range<usize>, String)>,
) -> Result<Vec<u8>> {
    patches.sort_by_key(|(r, _)| r.start);
    let mut next = Vec::with_capacity(bytes.len());
    let mut inverse = Vec::new();
    let mut cursor = 0;
    for (range, value) in patches {
        if range.start < cursor || range.start > range.end || range.end > bytes.len() {
            return Err("资源字段区间重叠或越界".into());
        }
        next.extend_from_slice(&bytes[cursor..range.start]);
        let at = next.len();
        next.extend_from_slice(value.as_bytes());
        inverse.push((at..next.len(), &bytes[range.clone()]));
        cursor = range.end;
    }
    next.extend_from_slice(&bytes[cursor..]);
    if next == bytes {
        return Err("没有可写入副本的变更".into());
    }
    let mut original = Vec::with_capacity(bytes.len());
    let mut pos = 0;
    for (range, old) in inverse {
        original.extend_from_slice(&next[pos..range.start]);
        original.extend_from_slice(old);
        pos = range.end;
    }
    original.extend_from_slice(&next[pos..]);
    if original != bytes {
        return Err("资源副本逆操作与原文件不符".into());
    }
    Ok(next)
}
