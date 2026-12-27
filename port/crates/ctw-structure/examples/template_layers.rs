//! Print a deterministic catalog of names only. Keep file output under
//! caller control, and reject installations with a different catalog.
use ctw_structure::{grid_edit::placement::requirements, template::decode};
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf};

fn main() {
    let levels = PathBuf::from(std::env::args_os().nth(1).expect("path to Levels"));
    let catalog: Vec<Value> = serde_json::from_str(include_str!(
        "../../../../app/src-tauri/src/data/structure_templates.json"
    ))
    .unwrap();
    let mut entries = BTreeMap::new();
    for row in catalog {
        let filename = row[0].as_str().unwrap();
        assert_eq!(
            std::path::Path::new(filename).file_name().unwrap(),
            filename
        );
        let data = fs::read(levels.join(filename)).unwrap();
        let template = decode(&data).unwrap();
        assert_eq!(row[1], template.grid.width);
        assert_eq!(row[2], template.grid.height);
        assert_eq!(row[4], data.len());
        assert_eq!(row[8], serde_json::json!(template.grid.bounds));
        assert_eq!(row[9], template.grid.version);
        let layers = requirements(&template, &data).unwrap();
        assert!(entries.insert(filename.to_string(), layers).is_none());
    }
    println!("{{");
    for (n, (filename, summary)) in entries.iter().enumerate() {
        println!(
            "  {}:{}{}",
            serde_json::to_string(filename).unwrap(),
            serde_json::to_string(summary).unwrap(),
            if n + 1 == entries.len() { "" } else { "," }
        );
    }
    println!("}}");
}
