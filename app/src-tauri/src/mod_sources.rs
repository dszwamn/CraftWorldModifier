//! File catalogs are hints for display. The running world remains authoritative
//! for item IDs, quantities and writes. A missing mods.txt is valid.
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub(super) fn plain(path: &Path) -> Option<fs::Metadata> {
    let meta = fs::symlink_metadata(path).ok()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return None;
        }
    }
    (!meta.is_symlink()).then_some(meta)
}

pub(super) fn disabled(mods: &Path) -> HashSet<String> {
    let path = mods.join("mods.txt");
    let settings = plain(&path)
        .filter(|m| m.is_file() && m.len() <= 65536)
        .and_then(|_| fs::read_to_string(path).ok())
        .unwrap_or_default();
    settings
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(';').skip(1);
            let id = parts.next()?.trim();
            let status = parts.next()?.trim();
            (!id.is_empty() && !status.is_empty() && !status.eq_ignore_ascii_case("enabled"))
                .then(|| id.to_lowercase())
        })
        .collect()
}

/// Accept only real directories. A package may contain an additional folder
/// before data/ or lang/. Do not follow directory links or scan art trees.
pub(super) fn folders(root: &Path, leaf: &str) -> Vec<PathBuf> {
    let mut dirs = vec![root.join(leaf)];
    let mods = root.join("mods");
    if !plain(&mods).is_some_and(|m| m.is_dir()) {
        return dirs;
    }
    let disabled = disabled(&mods);
    let mut pending = vec![(mods, 0usize)];
    while let Some((dir, depth)) = pending.pop() {
        let Ok(children) = fs::read_dir(dir) else {
            continue;
        };
        for child in children.flatten() {
            let path = child.path();
            if !child.file_type().is_ok_and(|k| k.is_dir())
                || !plain(&path).is_some_and(|m| m.is_dir())
            {
                continue;
            }
            let key = child.file_name().to_string_lossy().to_lowercase();
            if depth == 0 && disabled.contains(&key) {
                continue;
            }
            if key == leaf {
                dirs.push(path);
            } else if depth < 12
                && (depth == 0
                    || !matches!(key.as_str(), "data" | "lang" | "gfx" | "sound" | "levels"))
            {
                pending.push((path, depth + 1));
            }
        }
    }
    dirs[1..].sort();
    dirs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{equipment_resources as equip, resource_catalog as catalog};
    #[test]
    fn add_disable_reenable_and_remove_mod_refresh_all_file_views_at_same_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let mods = root.join("mods");
        let base = root.join("data");
        let package = mods.join("TestPack").join("nested");
        let data = package.join("data");
        let lang = package.join("lang");
        fs::create_dir_all(&base).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&lang).unwrap();
        let xml = |class: &str, title: &str, order| {
            format!(
            "<root><resource name='pack:gear.1' application='equip' class='{class}' title='{title}' order='{order}'/></root>")
        };
        fs::write(
            base.join("craft_resources.xml"),
            xml("boots", "原版靴子", 1),
        )
        .unwrap();
        let check = |class: &str, title: &str, order, files| {
            assert_eq!(equip::load_classes(root)["pack:gear.1"], class);
            assert_eq!(catalog::cached(Some(root))["pack:gear.1"].order, order);
            assert_eq!(catalog::localized_names(Some(root))["pack:gear.1"], title);
            assert_eq!(crate::recipe_files_in(root).len(), files);
            assert_eq!(crate::tech_tree_files_in(root).len(), files);
        };
        check("boots", "原版靴子", 1, 0);
        fs::write(
            data.join("craft_resources.xml"),
            xml("helmet", "%ModCap", 155),
        )
        .unwrap();
        fs::write(
            lang.join("craft_resources.csv"),
            "key;chinese\nModCap;模组战盔\n",
        )
        .unwrap();
        fs::write(
            data.join("recipes.xml"),
            "<root><recipe name='cap' produce='pack:gear.1' /></root>",
        )
        .unwrap();
        fs::write(data.join("techtree.csv"), "").unwrap();
        check("helmet", "模组战盔", 155, 1);
        fs::write(
            lang.join("craft_resources.csv"),
            "key;chinese\nModCap;更新后的战盔\n",
        )
        .unwrap();
        check("helmet", "更新后的战盔", 155, 1);
        fs::write(mods.join("mods.txt"), "0;testpack;disabled\n").unwrap();
        check("boots", "原版靴子", 1, 0);
        fs::write(mods.join("mods.txt"), "0;TESTPACK;Enabled\n").unwrap();
        check("helmet", "更新后的战盔", 155, 1);
        fs::remove_file(data.join("craft_resources.xml")).unwrap();
        check("boots", "原版靴子", 1, 1);
    }
}
