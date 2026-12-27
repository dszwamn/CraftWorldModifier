//! One independently rehearsed event per project. No queue state, XML payload
//! or caller-supplied filesystem path is used to generate the output.
use super::rehearsal::inspect_step;
use crate::{pandora_file, save_snapshots::digest, xml_bundle::Part, xml_copy};
use serde_json::{json, Value};
use std::path::Path;

type Result<T> = std::result::Result<T, String>;
pub(crate) const FORMAT: &str = "ctw-pandora-copy/1";
const FILE: &str = "data/pandora_events.xml";

pub(super) fn source(root: Option<&Path>) -> Result<String> {
    let builtin = crate::embedded_catalogs()["pandora_events"]
        .as_str()
        .ok_or("内嵌事件文件缺失")?;
    let Some(root) = root else {
        return Ok(builtin.to_owned());
    };
    let original = xml_copy::read(root, Path::new(FILE), 2 * 1024 * 1024)?;
    let xml = String::from_utf8(original).map_err(|_| "事件文件不是有效的 UTF-8")?;
    if xml.replace("\r\n", "\n") != builtin.replace("\r\n", "\n") {
        return Err("本机事件文件与内嵌目录不同，无法确认同名事件顺序".into());
    }
    Ok(xml)
}

pub(super) fn document(original: &str, step: &Value, bytes: usize) -> Result<Value> {
    let mut before = format!(
        "权重 {}，位置 {}",
        step["weight"].as_f64().ok_or("权重无效")?,
        step["place"].as_str().unwrap_or("默认")
    );
    for (field, label) in [("include", "限定"), ("exclude", "排除")] {
        if let Some(list) = step[field].as_str() {
            before.push_str(&format!("，{label} {list}"));
        }
    }
    let after = format!(
        "权重 1，位置不限，清除地图筛选，另有 {} 项权重归零",
        step["suppressed"]
    );
    let project = json!({
        "format": FORMAT, "fields":step["changed"],
        "files":[{"file":FILE,"original":original,"copy":step["copy_sha256"],"bytes":bytes}],
        "changes":[{"file":FILE,"file_revision":original,"id":step["key"],"index":step["index"],
            "field":"事件预设","before":before,"after":after}]
    });
    let revision = digest(&serde_json::to_vec(&project).map_err(|e| e.to_string())?);
    Ok(json!({"revision":revision,"project":project}))
}

pub(crate) fn for_bundle(root: &Path, raw: &str) -> Result<Part> {
    let saved: Value = serde_json::from_str(raw).map_err(|_| "事件预设清单格式无效")?;
    let key = saved["project"]["changes"][0]["id"]
        .as_str()
        .ok_or("缺少事件标识")?;
    let xml = source(Some(root))?;
    let (output, changed) = pandora_file::rewrite(&xml, key)?;
    let step = inspect_step(&xml, &output, key, changed)?;
    let document = document(&digest(xml.as_bytes()), &step, output.len())?;
    if saved != document {
        return Err("事件来源或预设与清单不符，请重新演练".into());
    }
    Ok(Part {
        document,
        outputs: [(FILE.into(), output.into_bytes())].into(),
    })
}
