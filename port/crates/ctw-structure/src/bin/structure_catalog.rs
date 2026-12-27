//! Generate the compact bundled catalog from locally installed level metadata.
//! No tile payloads or game files are copied into the application.
use ctw_structure::template;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::Path};
type Row = (String, u32, u32, bool, u64, String, String, String);

fn labels(name: &str) -> Option<(String, String, String)> {
    let stem = name.strip_suffix(".map")?;
    let (title, key) = match stem {
        "primal_greate_portal" => ("原始世界 · 大型传送门".to_string(), "portal"),
        "primal_portal" => ("原始世界 · 主传送门".to_string(), "portal"),
        _ => {
            let (prefix, id) = stem.rsplit_once('_')?;
            if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let (title, key) = match prefix {
                "primal_ancient_room" => ("原始世界 · 远古房间", "ancient"),
                "primal_golem_room" => ("原始世界 · 魔像房间", "golem"),
                "primal_dino_room" => ("原始世界 · 恐龙房间", "dino"),
                _ => return None,
            };
            (format!("{title} {id}"), key)
        }
    };
    let category = title
        .split_whitespace()
        .take(3)
        .collect::<Vec<_>>()
        .join(" ");
    Some((title, category, format!("primal_{key}")))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let folder = args
        .next()
        .ok_or("需要指定 Levels 目录和 --check 或 --write")?;
    let mode = args.next().ok_or("请指定 --check 或 --write")?;
    if (mode != "--check" && mode != "--write") || args.next().is_some() {
        return Err("请指定 --check 或 --write".into());
    }
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/src-tauri/src/data");
    let base: Vec<Row> = serde_json::from_slice(&fs::read(data.join("structure_catalog.json"))?)?;
    let mut index: BTreeMap<_, _> = base.into_iter().map(|r| (r.0.to_lowercase(), r)).collect();
    let mut rows = BTreeMap::new();
    let mut sizes_changed = 0;
    let (mut tiles, mut filled) = (0u64, 0usize);
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().into_string().map_err(|_| "无效文件名")?;
        let key = name.to_lowercase();
        if !key.ends_with(".map") {
            continue;
        }
        let bytes = fs::read(entry.path())?;
        let template = template::decode(&bytes).map_err(|e| format!("{name}: {e}"))?;
        let grid = template.grid;
        tiles += u64::from(grid.width * grid.height);
        filled += template.cells.len();
        let size = bytes.len() as u64;
        let (title, category, category_id) = if let Some(row) = index.remove(&key) {
            sizes_changed += usize::from(size != row.4);
            (row.5, row.6, row.7)
        } else {
            labels(&key).ok_or_else(|| format!("缺少新结构的中文分类 {name}"))?
        };
        let row = serde_json::json!([
            name,
            grid.width,
            grid.height,
            true,
            size,
            title,
            category,
            category_id,
            grid.bounds,
            grid.version
        ]);
        if rows.insert(key, row).is_some() {
            return Err("结构文件名重复".into());
        }
    }
    if !index.is_empty() {
        return Err(format!("缺少 {} 个基础结构文件", index.len()).into());
    }
    let catalog: Vec<Value> = rows.into_values().collect();
    let dest = data.join("structure_templates.json");
    let serialized = serde_json::to_string(&catalog)? + "\n";
    if mode == "--write" {
        fs::write(dest, &serialized)?;
    } else if fs::read_to_string(dest)? != serialized {
        return Err("安装目录和内嵌模板元数据不同".into());
    }
    println!(
        "validated {} templates, {} existing file sizes changed, {filled}/{tiles} populated cells",
        catalog.len(),
        sizes_changed
    );
    Ok(())
}
