//! Compare counts and cell positions on disk only. The adjacent backup need
//! not be older. Neither a slot name nor a serial links two world instances.
use super::{digest, json, response, Result, Source, Value};
use crate::{save_map::checked_bytes, save_structures::backup_path};
use ctw_structure::save_objects::inhabitants::{inspect, Census};
use std::path::{Path, PathBuf};

fn adjacent(path: &Path, raw: &[u8], data: &Census) -> Result<Value> {
    let backup = backup_path(path)?;
    let meta = std::fs::symlink_metadata(&backup).map_err(|e| e.to_string())?;
    let time = crate::file_modified_ms(&meta);
    let read = || checked_bytes(&backup, meta.len(), time);
    let bytes = read()?;
    if bytes.get(..8) != raw.get(..8) {
        return Err("版本或世界编号与备份不同".into());
    }
    let old = inspect(&bytes)?;
    if (old.width, old.height) != (data.width, data.height) {
        return Err("备份与所选存档的地图尺寸不符".into());
    }
    if read()? != bytes {
        return Err("核对期间备份内容变化".into());
    }
    Ok(json!({"ok":true,"sha256":digest(&bytes),"data":old}))
}

fn report(source: &Source, roots: &[PathBuf]) -> Result<Value> {
    let raw = source.read(roots)?;
    let path = source.path(roots)?;
    let data = inspect(&raw)?;
    let backup =
        adjacent(&path, &raw, &data).unwrap_or_else(|error| json!({"ok":false,"error":error}));
    if source.read(roots)? != raw {
        return Err("核对期间存档内容发生变化".into());
    }
    Ok(
        json!({"ok":true,"read_only":true,"live":false,"file":source.file(),
        "source_sha256":source.sha256(),"data":data,"backup":backup,"same_world_confirmed":false}),
    )
}

#[tauri::command(async)]
pub(crate) fn read_saved_inhabitants(source: Source) -> Value {
    response(report(&source, &crate::save_roots()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resident_plan::disk::tests::source;

    #[test]
    fn configured_typed_records_and_backup_do_not_imply_identity() {
        if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
            return;
        }
        let _isolated = crate::test_saves::isolated();
        let roots = crate::save_roots();
        let mut counts = [0usize; 9];
        let mut copied = false;
        for path in crate::save_map::paths(&roots) {
            let raw = std::fs::read(&path).unwrap();
            let src = source(&path, &raw);
            let r = read_saved_inhabitants(src.clone());
            assert_eq!(r["ok"], true, "{}", r["error"]);
            assert_eq!(r["read_only"], true);
            assert_eq!(r["live"], false);
            assert_eq!(r["same_world_confirmed"], false);
            assert_eq!(r["file"], src.file());
            assert_eq!(r["source_sha256"], digest(&raw));
            let now = inspect(&raw).unwrap();
            assert_eq!(r["data"], json!(now));
            counts[0] += 1;
            counts[1] += now.creatures;
            counts[2] += now.objects;
            counts[3] += now.pets.len();
            counts[4] += now.houses.len();
            counts[5] += now.doors.iter().filter(|e| e.id == "mportal").count();
            counts[6] += now.doors.iter().filter(|e| e.id == "mportal_s").count();
            if r["backup"]["ok"] == true {
                counts[7] += 1;
                let bytes = std::fs::read(backup_path(&path).unwrap()).unwrap();
                let old = inspect(&bytes).unwrap();
                assert_eq!(r["backup"]["sha256"], digest(&bytes));
                assert_eq!(r["backup"]["data"], json!(old));
                counts[8] += usize::from(old.pets != now.pets);
            }
            let mut bad = json!(src);
            bad["sha256"] = json!("f".repeat(64));
            assert_eq!(
                read_saved_inhabitants(serde_json::from_value(bad).unwrap())["ok"],
                false
            );
            if !copied {
                let dir = tempfile::tempdir().unwrap();
                let local = dir.path().join("slot1");
                std::fs::create_dir(&local).unwrap();
                let file = local.join(src.file());
                std::fs::write(&file, &raw).unwrap();
                let temp = source(&file, &raw);
                let roots = [dir.path().to_path_buf()];
                let read = || report(&temp, &roots).unwrap();
                let no_backup = read();
                assert_eq!(no_backup["ok"], true);
                assert_eq!(no_backup["backup"]["ok"], false);
                let bak = file.with_extension("sav.bak");
                std::fs::write(&bak, &raw).unwrap();
                assert_eq!(read()["backup"]["data"], json!(now));
                let mut damaged = raw.clone();
                damaged[4] ^= 1;
                std::fs::write(&bak, &damaged).unwrap();
                assert_eq!(read()["backup"]["ok"], false);
                std::fs::write(&bak, &raw[..raw.len() / 2]).unwrap();
                assert_eq!(read()["backup"]["ok"], false);
                assert_eq!(std::fs::read(&file).unwrap(), raw);
                copied = true;
            }
            assert_eq!(std::fs::read(path).unwrap(), raw);
        }
        eprintln!("saved census files/creatures/objects/pets/houses/timed/special/backups/pet_deltas {counts:?}");
        assert!(copied && counts[0] > 0);
    }
}
