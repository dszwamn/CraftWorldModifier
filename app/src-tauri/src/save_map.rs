//! Read-only material lookup. File names and timestamps never identify the
//! world. A matching pair of grids supplies names only, never write authority.
use super::save_snapshots::{digest, locate, plain, valid_slot};
use ctw_structure::save_map::{decode, SaveMap};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
};

type Tile = (u16, u16);
const MAX_BYTES: u64 = 64 * 1024 * 1024;

pub(super) fn paths(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for root in roots {
        if plain(root, true).is_err() {
            continue;
        }
        for slot in fs::read_dir(root).into_iter().flatten().flatten() {
            if !valid_slot(&slot.file_name().to_string_lossy())
                || plain(&slot.path(), true).is_err()
            {
                continue;
            }
            // Some slots have several worlds. Do not silently choose game1.
            for file in fs::read_dir(slot.path()).into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().to_ascii_lowercase();
                if name.ends_with(".sav")
                    && super::is_save_file(&name)
                    && plain(&file.path(), false).is_ok()
                {
                    paths.push(file.path());
                }
            }
        }
    }
    paths.sort();
    paths.dedup();
    paths
}

pub(super) fn stable_file(path: &Path) -> Option<Vec<u8>> {
    let file = fs::File::open(path).ok()?;
    let before = file.metadata().ok()?;
    if !(8..=MAX_BYTES).contains(&before.len()) || !before.is_file() {
        return None;
    }
    let mut bytes = Vec::with_capacity(before.len() as usize);
    (&file).take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 != before.len() {
        return None;
    }
    for after in [file.metadata().ok()?, fs::symlink_metadata(path).ok()?] {
        if !after.is_file()
            || after.len() != before.len()
            || after.modified().ok()? != before.modified().ok()?
        {
            return None;
        }
    }
    Some(bytes)
}

// A specific file selected from get_save_manager_catalog. Restrict to the
// supplied profile, and do not resolve a missing gameN.sav as another world.
pub(super) fn grid_file(
    roots: &[PathBuf],
    profile: &str,
    slot: &str,
    file: &str,
) -> Result<PathBuf, String> {
    if !file.to_ascii_lowercase().ends_with(".sav") || !super::is_save_file(file) {
        return Err("请选择槽位里的 gameN.sav 文件".into());
    }
    let root = roots
        .iter()
        .find(|p| p.to_str() == Some(profile))
        .ok_or("存档来源已变化，请刷新槽位")?;
    plain(root, true)?;
    let folder = locate(roots, slot, Some(profile))?;
    let path = folder.join(file);
    plain(&path, false)?;
    Ok(path)
}

pub(crate) fn checked_bytes(path: &Path, size: u64, modified_ms: u64) -> Result<Vec<u8>, String> {
    let check = || -> Result<(), String> {
        plain(path, false)?;
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.len() != size || crate::file_modified_ms(&meta) != modified_ms {
            return Err("存档已变化，请重新读取所选文件".into());
        }
        Ok(())
    };
    check()?;
    let bytes = stable_file(path).ok_or("存档读取期间发生变化")?;
    check()?;
    Ok(bytes)
}

/// A file the user selected from the slot catalog, before its digest is known.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CatalogWorld {
    profile: String,
    slot: String,
    file: String,
    size: u64,
    modified_ms: u64,
}

impl CatalogWorld {
    pub(crate) fn bind(self, roots: &[PathBuf]) -> Result<Selected, String> {
        let path = grid_file(roots, &self.profile, &self.slot, &self.file)?;
        let sha256 = digest(&checked_bytes(&path, self.size, self.modified_ms)?);
        Ok(Selected {
            profile: self.profile,
            slot: self.slot,
            file: self.file,
            size: self.size,
            modified_ms: self.modified_ms,
            sha256,
        })
    }
}

/// A concrete, digest-bound file in a recognized profile and slot.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selected {
    pub(crate) profile: String,
    pub(crate) slot: String,
    pub(crate) file: String,
    pub(crate) size: u64,
    pub(crate) modified_ms: u64,
    pub(crate) sha256: String,
}
impl Selected {
    pub(crate) fn path(&self, roots: &[PathBuf]) -> Result<PathBuf, String> {
        grid_file(roots, &self.profile, &self.slot, &self.file)
    }
    pub(crate) fn read(&self, roots: &[PathBuf]) -> Result<Vec<u8>, String> {
        if self.modified_ms == 0 || self.modified_ms > crate::now_ms() {
            return Err("存档的文件时间不可用，请检查本机时间".into());
        }
        let raw = checked_bytes(&self.path(roots)?, self.size, self.modified_ms)?;
        if digest(&raw) != self.sha256 {
            return Err("所选存档内容已变化，请重新读取所选文件".into());
        }
        Ok(raw)
    }
}

// Count cells only where both material layers agree. A changed cell is
// omitted entirely, including the side whose ID may still be the same.
fn material_rows(names: &BTreeMap<u16, String>, tiles: &[Tile], changed: &[usize]) -> Vec<Value> {
    let mut counts = BTreeMap::<u16, [usize; 2]>::new();
    for (index, &(front, inner)) in tiles.iter().enumerate() {
        if changed.binary_search(&index).is_ok() {
            continue;
        }
        if front != u16::MAX {
            counts.entry(front).or_default()[0] += 1;
        }
        if inner != u16::MAX {
            counts.entry(inner).or_default()[1] += 1;
        }
    }
    let translations = crate::item_display_names(&crate::read_config());
    names.iter().filter_map(|(id,name)|{
        let [front,inner]=*counts.get(id)?;
        let fallback=translations.get(&name.to_ascii_lowercase()).unwrap_or(name);
        let (title,group)=crate::map_labels::describe(name,fallback);
        Some(json!({"id":id,"name":name,"title":title,"group":group,
          "front":front,"inner":inner}))
    }).collect()
}

fn read_grid(
    roots: &[PathBuf],
    profile: &str,
    slot: &str,
    file: &str,
    size: u64,
    modified_ms: u64,
) -> Result<Value, String> {
    let path = grid_file(roots, profile, slot, file)?;
    let stamp = || -> Result<(), String> {
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if meta.len() != size || super::file_modified_ms(&meta) != modified_ms {
            return Err("存档文件已变化，请刷新槽位后重新读取".into());
        }
        Ok(())
    };
    stamp()?;
    let bytes = stable_file(&path).ok_or("地图文件过大、不可读或读取期间发生变化")?;
    let (map, environment) = ctw_structure::save_map::decode_environment(&bytes)?;
    let environment = environment.known_codes().then_some(environment);
    let materials = material_rows(&map.names, &map.tiles, &[]);
    let result = json!({
        "ok":true, "read_only":true, "profile":profile,"slot":slot,"file":file,
        "size":size,"modified_ms":modified_ms,"sha256":digest(&bytes),
        "magic":format!("0x{:x}",u32::from_le_bytes(bytes[..4].try_into().unwrap())),
        "version":u32::from_le_bytes(bytes[4..8].try_into().unwrap()),
        "width":map.width,"height":map.height,"tiles":map.tiles,"materials":materials,"environment":environment
    });
    stamp()?;
    Ok(result)
}

#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn get_offline_save_map(
    profile: String,
    slot: String,
    file: String,
    size: u64,
    modified_ms: u64,
) -> Value {
    read_grid(
        &super::save_roots(),
        &profile,
        &slot,
        &file,
        size,
        modified_ms,
    )
    .unwrap_or_else(|error| json!({"ok":false,"error":error}))
}

#[derive(Default)]
pub(super) struct Reference {
    pub names: BTreeMap<u16, String>,
    total: usize,
    decoded: usize,
    same_size: usize,
    matching: usize,
    changed: Vec<usize>,
    conflict: bool,
    differences: Option<usize>,
}

impl Reference {
    fn observe(&mut self, map: SaveMap, tiles: &[Tile], width: usize) {
        self.decoded += 1;
        if width == 0
            || map.width != width
            || map.height * width != tiles.len()
            || map.tiles.len() != tiles.len()
        {
            return;
        }
        self.same_size += 1;
        let mut changed = Vec::new();
        let mut differences = 0;
        let mut populated = 0;
        for (i, (&old, &now)) in map.tiles.iter().zip(tiles).enumerate() {
            if old != (u16::MAX, u16::MAX) {
                populated += 1;
            }
            if old != now {
                differences += 1;
                if changed.len() <= tiles.len() / 1000 {
                    changed.push(i);
                }
            }
        }
        let was_exact = self.differences == Some(0);
        self.differences = Some(self.differences.map_or(differences, |v| v.min(differences)));
        // A running world may have changed since its last save. Require at
        // least 99.9% agreement relative to populated cells (empty sky alone
        // cannot qualify). A room intersecting ANY difference is excluded.
        if differences > 0 && (differences > populated / 1000 || was_exact) {
            return;
        }
        if differences == 0 && !was_exact {
            self.matching = 0;
            self.conflict = false;
        }
        self.matching += 1;
        if self.matching == 1 {
            self.names = map.names;
            self.changed = changed;
        } else if self.changed != changed
            || !self.names.iter().all(|(id, name)| {
                map.names
                    .get(id)
                    .is_some_and(|other| name.eq_ignore_ascii_case(other))
            })
            || self.names.len() != map.names.len()
        {
            self.conflict = true;
            self.names.clear();
        }
    }

    pub fn agrees(&self, bounds: &Value, width: usize) -> bool {
        if width == 0 || self.names.is_empty() {
            return false;
        }
        let [Some(x), Some(y), Some(w), Some(h)] = ["col", "row", "width", "height"]
            .map(|key| bounds[key].as_u64().and_then(|n| usize::try_from(n).ok()))
        else {
            return false;
        };
        w > 0
            && h > 0
            && x.checked_add(w).is_some_and(|v| v <= width)
            && y.checked_add(h).is_some()
            && !self.changed.iter().any(|pos| {
                (x..x + w).contains(&(pos % width)) && (y..y + h).contains(&(pos / width))
            })
    }

    fn comparison(&self, tiles: &[Tile]) -> Value {
        let (rows, changed) = if self.names.is_empty() || self.conflict {
            (Vec::new(), &[][..])
        } else {
            (
                material_rows(&self.names, tiles, &self.changed),
                self.changed.as_slice(),
            )
        };
        json!({"ok":true,"source":self.summary(),"materials":rows,"excluded":changed})
    }

    pub fn summary(&self) -> Value {
        json!({
            "state":if self.conflict {"conflict"} else if !self.names.is_empty() {if self.changed.is_empty() {"grid"} else {"regional"}} else if self.same_size>0 {"different"} else {"unavailable"},
            "files":self.total, "decoded":self.decoded, "same_size":self.same_size,
            "matching":self.matching, "different_cells":self.differences, "materials": self.names.len(),
        })
    }
}

pub(super) fn lookup(tiles: &[Tile], width: usize) -> Reference {
    let mut reference = Reference::default();
    for path in paths(&super::save_roots()) {
        reference.total += 1;
        if let Some(map) = stable_file(&path).and_then(|b| decode(&b).ok()) {
            reference.observe(map, tiles, width);
        }
    }
    reference
}

/// The viewer supplies the two layers it is already displaying. This call
/// performs no live read and never uses inventory numbers to label blocks.
#[tauri::command(async, rename_all = "snake_case")]
pub(super) fn compare_map_materials(
    width: usize,
    height: usize,
    front: Vec<u16>,
    inner: Vec<u16>,
) -> Value {
    if !(1..=1000).contains(&width)
        || !(1..=1000).contains(&height)
        || width * height > 200_000
        || width * height != front.len()
        || front.len() != inner.len()
    {
        return json!({"ok":false,"error":"地图尺寸或两层格数不匹配"});
    }
    let tiles = front.into_iter().zip(inner).collect::<Vec<_>>();
    lookup(&tiles, width).comparison(&tiles)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comparison_skips_both_layers_of_any_changed_cell() {
        let mut tiles = vec![(0, 1); 1000];
        let original = SaveMap {
            width: 100,
            height: 10,
            tiles: tiles.clone(),
            names: BTreeMap::from([(0, "dirt".into()), (1, "stone".into())]),
        };
        tiles[333] = (0, 2);
        let mut r = Reference::default();
        r.observe(original.clone(), &tiles, 100);
        let view = r.comparison(&tiles);
        assert_eq!(view["excluded"], json!([333]));
        assert_eq!(view["materials"][0]["id"], 0);
        assert_eq!(view["materials"][0]["front"], 999);
        assert_eq!(view["materials"][1]["inner"], 999);
        assert_eq!(view["materials"].as_array().unwrap().len(), 2);
        let mut conflict = original;
        conflict.names.insert(1, "sand".into());
        r.observe(conflict, &tiles, 100);
        assert_eq!(r.comparison(&tiles)["materials"], json!([]));
        assert_eq!(r.comparison(&tiles)["excluded"], json!([]));
        for (w, h) in [(0, 1), (2, 2), (usize::MAX, usize::MAX), (1, 1001)] {
            assert_eq!(compare_map_materials(w, h, vec![0], vec![1])["ok"], false);
        }
        assert_eq!(compare_map_materials(1, 1, vec![1], vec![])["ok"], false);
    }

    #[test]
    fn identical_grids_may_share_names_but_disagreement_disables_lookup() {
        let tiles = vec![(1, 2), (2, u16::MAX)];
        let mut map = SaveMap {
            width: 2,
            height: 1,
            tiles: tiles.clone(),
            names: BTreeMap::from([(1, "sand".into()), (2, "stone".into())]),
        };
        let mut r = Reference::default();
        r.observe(map.clone(), &tiles, 1);
        assert_eq!(r.summary()["state"], "unavailable");
        r.observe(map.clone(), &[(1, 1), tiles[1]], 2);
        assert_eq!(r.summary()["different_cells"], 1);
        assert!(r.names.is_empty());
        r.observe(map.clone(), &tiles, 2);
        map.names.insert(2, "Stone".into());
        r.observe(map.clone(), &tiles, 2);
        assert_eq!(r.summary()["state"], "grid");
        assert_eq!(r.summary()["matching"], 2);
        map.names.insert(2, "wall".into());
        r.observe(map.clone(), &tiles, 2);
        r.observe(map, &tiles, 2);
        assert_eq!(r.summary()["state"], "conflict");
        assert!(r.names.is_empty());
    }

    #[test]
    fn isolated_difference_allows_only_unchanged_room_and_exact_takes_precedence() {
        let tiles = vec![(1, 2); 2000];
        let mut map = SaveMap {
            width: 100,
            height: 20,
            tiles: tiles.clone(),
            names: BTreeMap::from([(1, "sand".into()), (2, "stone".into())]),
        };
        let mut r = Reference::default();
        map.tiles[303] = (1, u16::MAX);
        r.observe(map.clone(), &tiles, 100);
        assert_eq!(r.summary()["state"], "regional");
        let region = |col, row| json!({"col":col,"row":row,"width":3,"height":3});
        assert!(!r.agrees(&region(1, 1), 100));
        assert!(!r.agrees(&region(3, 3), 100));
        assert!(r.agrees(&region(4, 3), 100));
        assert!(r.agrees(&region(3, 4), 100));
        assert!(!r.agrees(&json!({}), 100));
        map.tiles[303] = (1, 2);
        map.tiles[304] = (1, u16::MAX);
        r.observe(map.clone(), &tiles, 100);
        assert_eq!(r.summary()["state"], "conflict");
        map.tiles[304] = (1, 2);
        r.observe(map.clone(), &tiles, 100);
        assert!(r.agrees(&region(3, 3), 100));
        map.tiles[304] = (1, u16::MAX);
        r.observe(map, &tiles, 100);
        assert_eq!(r.summary()["state"], "grid");
        let mut sparse = Reference::default();
        let mostly_empty = vec![(u16::MAX, u16::MAX); 2000];
        let mut disk = SaveMap {
            width: 100,
            height: 20,
            tiles: mostly_empty.clone(),
            names: BTreeMap::from([(1, "sand".into())]),
        };
        disk.tiles[303] = (1, u16::MAX);
        sparse.observe(disk, &mostly_empty, 100);
        assert!(sparse.names.is_empty());
    }

    #[test]
    fn only_numbered_game_files_in_direct_slots() {
        let dir = tempfile::tempdir().unwrap();
        for folder in ["slot2", "slot3", "slot4.bak", "slot5/nested", "example"] {
            let slot = dir.path().join(folder);
            fs::create_dir_all(&slot).unwrap();
            for file in [
                "game1.sav",
                "GAME2.SAV",
                "game1.sav.bak",
                "game.sav",
                "info",
                "other.sav",
            ] {
                fs::write(slot.join(file), b"01234567").unwrap();
            }
        }
        let paths = paths(&[dir.path().to_owned()]);
        assert_eq!(paths.len(), 4);
        assert!(paths.iter().all(|p| stable_file(p).unwrap() == b"01234567"));
    }

    #[test]
    fn single_world_requires_catalog_identity_and_unmodified_file() {
        let root = tempfile::tempdir().unwrap();
        let roots = [root.path().join("local"), root.path().join("steam")];
        let file = "game2.sav";
        for path in &roots {
            fs::create_dir_all(path.join("slot2")).unwrap();
            fs::write(path.join("slot2/game2.sav"), [0; 24]).unwrap();
        }
        let source = roots[1].to_str().unwrap();
        let path = grid_file(&roots, source, "slot2", file).unwrap();
        assert_eq!(path, roots[1].join("slot2/game2.sav"));
        let at = super::super::file_modified_ms(&fs::metadata(&path).unwrap());
        assert!(read_grid(&roots, source, "slot2", file, 24, at)
            .unwrap_err()
            .contains("未识别"));
        assert!(read_grid(&roots, source, "slot2", file, 25, at)
            .unwrap_err()
            .contains("已变化"));
        assert!(read_grid(&roots, source, "slot2", file, 24, at + 1)
            .unwrap_err()
            .contains("已变化"));
        for bad in [
            "info",
            "game1.sav",
            "game2.sav.bak",
            "game2.sav/../game2.sav",
            "../slot2/game2.sav",
            "C:\\game2.sav",
        ] {
            assert!(grid_file(&roots, source, "slot2", bad).is_err());
        }
        assert!(grid_file(&roots, "unknown", "slot2", file).is_err());
        assert!(grid_file(&roots, source, "slot2/../slot2", file).is_err());
        fs::create_dir(roots[1].join("slot2/game3.sav")).unwrap();
        assert!(grid_file(&roots, source, "slot2", "game3.sav").is_err());
    }

    #[test]
    fn configured_save_map_views() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none()
            && std::env::var_os("CTW_SAVE_MAP_FIXTURES").is_none()
        {
            return;
        }
        let catalog = crate::get_save_manager_catalog();
        let mut views = Vec::new();
        let mut files = 0;
        for row in catalog["slots"].as_array().unwrap() {
            let mut slot_views = Vec::new();
            let all = row["files"].as_array().unwrap();
            for file in all {
                let name = file["name"].as_str().unwrap();
                if !name.to_ascii_lowercase().ends_with(".sav") || !crate::is_save_file(name) {
                    continue;
                }
                let map = get_offline_save_map(
                    row["profile"].as_str().unwrap().to_owned(),
                    row["slot"].as_str().unwrap().to_owned(),
                    name.into(),
                    file["size"].as_u64().unwrap(),
                    file["modified_ms"].as_u64().unwrap(),
                );
                assert_eq!(map["ok"], true, "{}", map["error"]);
                assert_eq!(map["read_only"], true);
                assert_eq!(map["file"], file["name"]);
                assert_eq!(
                    map["tiles"].as_array().unwrap().len() as u64,
                    map["width"].as_u64().unwrap() * map["height"].as_u64().unwrap()
                );
                let actual = map["tiles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|pair| pair.as_array().unwrap())
                    .filter(|id| **id != u16::MAX)
                    .count();
                let layers = map["materials"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|m| m["front"].as_u64().unwrap() + m["inner"].as_u64().unwrap())
                    .sum::<u64>();
                assert_eq!(layers, actual as u64);
                files += 1;
                slot_views.push(map);
            }
            // Capture one multi-world slot for UI replay, or the first single
            // world if no multi-world example is available on this machine.
            if slot_views.len() > views.len() {
                views = slot_views;
            }
        }
        assert!(files > 0);
        eprintln!("offline map views: files={files}, selected={}", views.len());
        if std::env::var_os("CTW_SAVE_MAP_FIXTURES").is_some() {
            println!("CTW_SAVE_MAPS={}", json!({"catalog":catalog,"views":views}));
        }
    }

    #[test]
    fn configured_world_grids_are_read_only() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let files = paths(&crate::save_roots());
        assert!(!files.is_empty());
        let mut versions = BTreeMap::new();
        let mut grids = BTreeMap::new();
        for path in &files {
            let bytes = stable_file(path).expect("snapshot changed");
            let map = decode(&bytes).expect("incomplete world map");
            *versions
                .entry(format!(
                    "0x{:x}/{}",
                    u32::from_le_bytes(bytes[..4].try_into().unwrap()),
                    u32::from_le_bytes(bytes[4..8].try_into().unwrap())
                ))
                .or_insert(0usize) += 1;
            *grids.entry((map.width, map.height)).or_insert(0usize) += 1;
            assert_eq!(map.tiles.len(), map.width * map.height);
        }
        eprintln!(
            "save grids: files={} versions={versions:?} sizes={grids:?}",
            files.len()
        );
    }

    #[test]
    fn configured_environment_distributions() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let mut codes = BTreeMap::new();
        let mut files = 0;
        for path in paths(&crate::save_roots()) {
            let data = stable_file(&path).unwrap();
            let (map, env) = ctw_structure::save_map::decode_environment(&data).unwrap();
            assert_eq!(env.water.len(), map.tiles.len());
            assert_eq!(env.explored.len(), map.tiles.len());
            let key = (
                crate::read_u32_at(&data, 0).unwrap(),
                crate::read_u32_at(&data, 4).unwrap(),
            );
            let group = codes.entry(key).or_insert_with(BTreeMap::new);
            for &v in &env.water {
                *group.entry(v).or_insert(0usize) += 1;
            }
            if !env.known_codes() {
                eprintln!(
                    "environment: unrecognized codes {key:?} in {}x{}",
                    map.width, map.height
                );
            }
            files += 1;
        }
        assert!(files > 0);
        eprintln!("environment: {files} maps {codes:?}");
    }
    #[test]
    #[ignore = "Requires a loaded read-only world with a recently saved map"]
    fn configured_environment_read_only_match() {
        let status = crate::connection_status();
        assert!(ctw_memory::supports_steam_read(status.read_only_build));
        let world = crate::map_scan();
        assert_eq!(world["ok"], true);
        let mut matches = Vec::new();
        for path in paths(&crate::save_roots()) {
            let data = stable_file(&path).unwrap();
            let (map, env) = ctw_structure::save_map::decode_environment(&data).unwrap();
            if world["width"] != map.width || world["height"] != map.height {
                continue;
            }
            let n = map.tiles.len();
            let tiles = map
                .tiles
                .iter()
                .enumerate()
                .filter(|(i, (a, b))| world["front"][*i] == *a && world["w2"][*i] == *b)
                .count();
            if n - tiles > n / 1000 {
                continue;
            }
            let water = env
                .water
                .iter()
                .enumerate()
                .filter(|(i, v)| world["water"][*i] == **v)
                .count();
            let explored = env
                .explored
                .iter()
                .enumerate()
                .filter(|(i, v)| world["explored"][*i] == **v)
                .count();
            let wet = env.water.iter().filter(|&&v| v & 31 != 0).count();
            let hidden = env.explored.iter().filter(|&&v| v == 0).count();
            let magic = crate::read_u32_at(&data, 0).unwrap();
            eprintln!("environment: live vs {magic:#x}, {n} cells, {tiles} materials, {water} water ({wet} wet), {explored} explored ({hidden} hidden)");
            if std::env::var_os("CTW_CHECK_WATER_SERIES").is_some() {
                let read_water = |view: &Value| -> Vec<u8> {
                    assert_eq!(view["ok"], true);
                    for key in ["pid", "width", "height", "front", "w2", "explored"] {
                        assert!(
                            view[key] == world[key],
                            "world or terrain changed during water observation: {key}"
                        );
                    }
                    let values = view["water"].as_array().unwrap();
                    assert_eq!(values.len(), n);
                    values
                        .iter()
                        .map(|v| u8::try_from(v.as_u64().unwrap()).unwrap())
                        .collect()
                };
                let first = read_water(&world);
                let mut last = first.clone();
                let mut varying = vec![false; n];
                let mut different = vec![false; n];
                for sample in 0..=2 {
                    let now = if sample == 0 {
                        first.clone()
                    } else {
                        read_water(&crate::map_scan())
                    };
                    let mut changes = BTreeMap::new();
                    for (i, &v) in now.iter().enumerate() {
                        varying[i] |= v != last[i];
                        if env.water[i] != v {
                            different[i] = true;
                            *changes.entry((env.water[i], v)).or_insert(0usize) += 1;
                        }
                    }
                    let wet_now = now.iter().filter(|&&v| v & 31 != 0).count();
                    eprintln!(
                        "water observation {sample}: wet={wet_now}, disk to live {changes:?}"
                    );
                    last = now;
                }
                let changed = varying.iter().filter(|&&v| v).count();
                let fixed = different
                    .iter()
                    .zip(&varying)
                    .filter(|(d, v)| **d && !**v)
                    .count();
                let stable = stable_file(&path).is_some_and(|bytes| bytes == data);
                eprintln!("water sample disk={} stable={stable} changing={changed} persistent differences={fixed}", &digest(&data)[..12]);
            }
            if env.known_codes()
                && (1..n).contains(&wet)
                && (1..n).contains(&hidden)
                && n - explored <= n / 1000
                && n - water <= n / 200
            {
                matches.push((magic, n, tiles, water, explored));
            }
        }
        assert!(
            !matches.is_empty(),
            "no sufficiently similar disk sample with both wet and dry, hidden and revealed cells"
        );
    }
}
