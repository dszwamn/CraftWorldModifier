use super::*;
use crate::save_map::Selected;
use crate::save_structures::{backup_path, generation::review, report};
use ctw_structure::grid_edit::{self, room::select_picked_layers, Filter, Layer, Stroke};
use std::{
    fs,
    time::{Duration, UNIX_EPOCH},
};

fn packet(header: &Value, raw: &[u8]) -> Vec<u8> {
    let header = serde_json::to_vec(header).unwrap();
    let mut data = (header.len() as u32).to_le_bytes().to_vec();
    data.extend(header);
    data.extend(raw);
    data
}

pub(crate) fn selected(path: &Path) -> Selected {
    let slot = path.parent().unwrap();
    let meta = fs::metadata(path).unwrap();
    Selected {
        profile: slot.parent().unwrap().to_str().unwrap().to_owned(),
        slot: slot.file_name().unwrap().to_str().unwrap().to_owned(),
        file: path.file_name().unwrap().to_str().unwrap().to_owned(),
        size: meta.len(),
        modified_ms: crate::file_modified_ms(&meta),
        sha256: digest(&fs::read(path).unwrap()),
    }
}

// Construct a controlled earlier state from an isolated, real file. Only one
// verified object and at most two of the many matching layers are absent.
// Reversing these changes must produce the entire earlier file byte for byte.
#[derive(Clone)]
pub(crate) struct Example {
    pub(crate) prior: Vec<u8>,
    pub(crate) header: Value,
    pub(crate) index: usize,
    pub(crate) cells: usize,
    unoccupied: Vec<Stroke>,
}

impl Example {
    // Independently remove a single class of data, without using the
    // generation comparison or its mask to produce the expected bytes.
    pub(crate) fn single(&self, raw: &[u8], mode: &str) -> Self {
        let mut sample = self.clone();
        sample.header["mode"] = json!(mode);
        match mode {
            "objects" => {
                let id = self.header["serials"][0].as_u64().unwrap() as u32;
                sample.prior = save_objects::remove_from_project(raw, raw, &[id])
                    .unwrap()
                    .bytes;
                sample.cells = 0;
            }
            "layers" => {
                sample.header["serials"] = json!([]);
                sample.cells = self.unoccupied.len();
                sample.prior = grid_edit::prepare(raw.to_vec(), &self.unoccupied)
                    .unwrap()
                    .copy
                    .unwrap();
            }
            _ => panic!("unexpected mode"),
        }
        sample.header["pair"]["earlier"]["size"] = json!(sample.prior.len());
        sample.header["pair"]["earlier"]["sha256"] = json!(digest(&sample.prior));
        sample
    }
}
pub(crate) fn example(source: &Selected, raw: &[u8], levels: &Path) -> Option<Example> {
    let (grid, table) = save_objects::decode(raw).unwrap();
    if table.objects.iter().any(|o| !o.on_map) {
        return None;
    }
    let (info, _) = report(&grid, &table, Some(levels), None).unwrap();
    for room in info["rooms"]
        .as_array()?
        .iter()
        .filter(|r| r["state"] == "matched")
    {
        let key = room["template_key"].as_str()?;
        let (basis, index) = matched_basis(grid.clone(), &table, levels, key).ok()?;
        let ids = room["anchors"]
            .as_array()?
            .iter()
            .map(|v| table.objects[v.as_u64().unwrap() as usize].serial)
            .collect::<Vec<_>>();
        let protected = save_objects::removal_protection(raw, &ids).ok()?;
        for id in ids {
            if protected.contains_key(&id) {
                continue;
            }
            let o = table.objects.iter().find(|o| o.serial == id)?;
            let anchor = o.anchor()?;
            let at = anchor.row * grid.width + anchor.col;
            let Ok(sel) = select_picked_layers(&basis, &table.rooms, index, Scope::Both, &[anchor])
            else {
                continue;
            };
            if sel.released == 0 || sel.cells.len() < 3 {
                continue;
            }
            let mut candidates = sel.cells.iter().collect::<Vec<_>>();
            candidates.sort_by_key(|c| c.0 != at);
            let mut steps = Vec::new();
            for &(i, f, g) in candidates {
                let (a, b) = grid.tiles[i];
                let (layer, material) = if f != a {
                    (Layer::Front, a)
                } else if g != b {
                    (Layer::Inner, b)
                } else {
                    continue;
                };
                if grid
                    .tiles
                    .iter()
                    .filter(|(x, y)| *x == material || *y == material)
                    .take(3)
                    .count()
                    < 3
                {
                    continue;
                }
                let (x, y) = (i % grid.width, i / grid.width);
                steps.push(Stroke {
                    layer,
                    left: x,
                    right: x,
                    top: y,
                    bottom: y,
                    filter: Filter::Only(material),
                    target: u16::MAX,
                });
                if steps.len() == 2 {
                    break;
                }
            }
            let unoccupied = steps
                .iter()
                .copied()
                .filter(|s| s.top * grid.width + s.left != at)
                .collect::<Vec<_>>();
            if unoccupied.is_empty() {
                continue;
            }
            let reduced = grid_edit::prepare(raw.to_vec(), &steps)
                .unwrap()
                .copy
                .unwrap();
            let prior = save_objects::remove_from_project(raw, &reduced, &[id])
                .unwrap()
                .bytes;
            let (_, old) = save_objects::decode(&prior).unwrap();
            let traces = save_objects::trace_anchors(&old, &table, &[id]).unwrap();
            if !super::unambiguous_new(&traces[0], &table) {
                continue;
            }
            let pair = json!({"source":source,"template_key":key,"earlier":{"backup":false,
                "size":prior.len(),"modified_ms":source.modified_ms-1000,"sha256":digest(&prior)}});
            return Some(Example {
                prior,
                unoccupied,
                index,
                cells: steps.len(),
                header: json!({"pair":pair,"scope":"both","serials":[id]}),
            });
        }
    }
    None
}

pub(crate) fn replay(source: &Selected, raw: &[u8], levels: &Path) -> Option<Value> {
    let sample = example(source, raw, levels)?;
    let roots = crate::save_roots();
    let pair = review(
        &roots,
        Some(levels),
        &packet(&sample.header["pair"], &sample.prior),
    )
    .unwrap();
    let preview = run(&roots, levels, &packet(&sample.header, &sample.prior), None).unwrap();
    assert_eq!(preview["summary"]["copy_sha256"], digest(&sample.prior));
    let mut value = json!({"room":sample.index,"pair":pair,"preview":preview});
    for kind in ["objects", "layers"] {
        let only = sample.single(raw, kind);
        let mut mixed = only.header.clone();
        mixed["pair"] = sample.header["pair"].clone();
        let separate = run(&roots, levels, &packet(&mixed, &sample.prior), None).unwrap();
        let isolated = run(&roots, levels, &packet(&only.header, &only.prior), None).unwrap();
        let specific = review(
            &roots,
            Some(levels),
            &packet(&only.header["pair"], &only.prior),
        )
        .unwrap();
        assert_eq!(separate["summary"]["copy_sha256"], digest(&only.prior));
        assert_eq!(isolated["summary"]["copy_sha256"], digest(&only.prior));
        value[kind] = json!({"pair":specific,"preview":isolated,"mixed":separate});
    }
    Some(value)
}

pub(crate) fn install_prior(root: &Path, path: &Path, sample: &Example) {
    let file = path.with_extension("sav.bak");
    assert!(file
        .parent()
        .unwrap()
        .canonicalize()
        .unwrap()
        .starts_with(root.canonicalize().unwrap()));
    fs::write(&file, &sample.prior).unwrap();
    assert_eq!(backup_path(path).unwrap(), file);
    fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(
            UNIX_EPOCH
                + Duration::from_millis(
                    sample.header["pair"]["earlier"]["modified_ms"]
                        .as_u64()
                        .unwrap(),
                ),
        )
        .unwrap();
}

pub(crate) fn export_retained(
    roots: &[PathBuf],
    levels: &Path,
    sample: &Example,
    folder: &Path,
) -> PathBuf {
    let mut h = sample.header.clone();
    let preview = run(roots, levels, &packet(&h, &sample.prior), None).unwrap();
    h["keep_sources"] = json!(true);
    assert!(run(roots, levels, &packet(&h, &sample.prior), None).is_err());
    h["revision"] = preview["revision"].clone();
    let result = run(roots, levels, &packet(&h, &sample.prior), Some(folder)).unwrap();
    assert_eq!(result["kept_sources"], true);
    assert_eq!(result["revision"], preview["revision"]);
    Path::new(result["save_path"].as_str().unwrap())
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn configured_separate_previews_keep_the_other_kind_and_reject_stale_modes() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::test_saves::current().expect("temporary slots");
    let levels = crate::local_data::file_root().unwrap().join("Levels");
    let out = tempfile::tempdir().unwrap();
    let mut count = 0;
    for path in crate::save_map::paths(&roots) {
        let raw = fs::read(&path).unwrap();
        let source = selected(&path);
        let Some(sample) = example(&source, &raw, &levels) else {
            continue;
        };
        let joint = run(
            &roots,
            &levels,
            &packet(&sample.header, &sample.prior),
            None,
        )
        .unwrap();
        assert!(joint["summary"].get("mode").is_none());
        assert!(joint["summary"].get("preserved_objects").is_none());
        let (_, before) = save_objects::decode(&raw).unwrap();
        for kind in ["layers", "objects"] {
            let only = sample.single(&raw, kind);
            let objects = kind == "objects";
            let pair = review(
                &roots,
                Some(&levels),
                &packet(&only.header["pair"], &only.prior),
            )
            .unwrap();
            assert_eq!(pair["changes"]["added"], only.cells);
            assert_eq!(pair["records"]["split"].is_object(), objects);
            if objects {
                assert_eq!(pair["records"]["protected"], json!({}));
                assert_eq!(
                    pair["records"]["split"]["selected"][0]["serial"],
                    sample.header["serials"][0]
                );
            }
            // Run once with only one kind of addition and once with both.
            let mut previous = Value::Null;
            for input in [&only, &sample] {
                let mut h = only.header.clone();
                h["pair"] = input.header["pair"].clone();
                let preview = run(&roots, &levels, &packet(&h, &input.prior), None).unwrap();
                let s = &preview["summary"];
                assert_eq!(s["mode"], kind);
                assert_eq!(s["proof"].is_object(), objects);
                assert_eq!(s["cells"], only.cells);
                assert_eq!(s["size"], only.prior.len());
                assert_eq!(s["copy_sha256"], digest(&only.prior));
                assert_eq!(
                    s["grid_sha256"],
                    if objects {
                        digest(&raw)
                    } else {
                        digest(&only.prior)
                    }
                );
                assert_eq!(
                    s["preserved_objects"],
                    before.objects.len() - usize::from(objects)
                );
                assert_eq!(s["released_layers"], 0);
                assert_eq!(
                    s["selection"]["unselected"],
                    if objects { input.cells } else { 0 }
                );
                assert_eq!(
                    s["selection"]["occupied"],
                    if objects { 0 } else { input.cells - only.cells }
                );
                assert_eq!(s["can_delete"], false);
                assert_eq!(s["ownership_confirmed"], false);
                assert_ne!(preview["revision"], previous);
                assert_ne!(preview["revision"], joint["revision"]);
                previous = preview["revision"].clone();
                if count == 0 {
                    h["revision"] = joint["revision"].clone();
                    assert!(
                        run(&roots, &levels, &packet(&h, &input.prior), Some(out.path())).is_err()
                    );
                    h["revision"] = Value::Null;
                    h["mode"] = json!(if objects { "layers" } else { "objects" });
                    assert!(run(&roots, &levels, &packet(&h, &input.prior), None).is_err());
                    h["mode"] = json!("unknown");
                    assert!(run(&roots, &levels, &packet(&h, &input.prior), None).is_err());
                    if objects {
                        h["mode"] = json!("objects");
                        h["scope"] = json!("front");
                        assert!(run(&roots, &levels, &packet(&h, &input.prior), None).is_err());
                    }
                }
            }
        }
        assert!(source.read(&roots).unwrap() == raw);
        count += 1;
    }
    assert_eq!(fs::read_dir(out.path()).unwrap().count(), 0);
    assert!(count > 0);
    eprintln!(
        "separate previews: {count} files, {} single and {} mixed observations",
        count * 2,
        count * 2
    );
}

#[test]
fn configured_reconstructs_the_entire_controlled_earlier_file_and_rejects_stale_evidence() {
    if std::env::var_os("CTW_STEAM_READ_BASELINE").is_none() {
        return;
    }
    let _scope = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let levels = crate::local_data::file_root().unwrap().join("Levels");
    let out = tempfile::tempdir().unwrap();
    let mut count = 0;
    let mut cells = 0;
    let mut kept = 0;
    for path in crate::save_map::paths(&roots) {
        let raw = fs::read(&path).unwrap();
        let source = selected(&path);
        let Some(sample) = example(&source, &raw, &levels) else {
            continue;
        };
        let mut header = sample.header;
        let pair = review(
            &roots,
            Some(&levels),
            &packet(&header["pair"], &sample.prior),
        )
        .unwrap();
        assert_eq!(pair["changes"]["added"], sample.cells);
        assert_eq!(
            pair["records"]["split"]["selected"][0]["serial"],
            header["serials"][0]
        );
        assert_eq!(pair["records"]["protected"], json!({}));
        let preview = run(&roots, &levels, &packet(&header, &sample.prior), None).unwrap();
        let s = &preview["summary"];
        assert_eq!(s["cells"], sample.cells);
        assert_eq!(s["proof"]["removed"], 1);
        assert_eq!(s["copy_sha256"], digest(&sample.prior));
        assert_eq!(s["ownership_confirmed"], false);
        kept += pair["changes"]["unchanged"].as_u64().unwrap();
        cells += sample.cells;
        count += 1;
        if count == 1 {
            // A backup can be replaced between reading, reviewing and
            // publishing even when its size and timestamp are preserved.
            let mut comparison = header.clone();
            comparison["pair"]["earlier"]["backup"] = json!(true);
            let isolated = tempfile::tempdir().unwrap();
            let slot = isolated.path().join("slot1");
            fs::create_dir(&slot).unwrap();
            let staged = slot.join(&source.file);
            fs::write(&staged, &raw).unwrap();
            let here = selected(&staged);
            comparison["pair"]["source"] = json!(here);
            let fixture = Example {
                header: comparison.clone(),
                prior: sample.prior.clone(),
                cells: sample.cells,
                index: sample.index,
                unoccupied: sample.unoccupied.clone(),
            };
            install_prior(isolated.path(), &staged, &fixture);
            let local = vec![isolated.path().to_path_buf()];
            let prior = backup_path(&staged).unwrap();
            let read = run(&local, &levels, &packet(&comparison, &[]), None).unwrap();
            assert_eq!(read["summary"]["copy_sha256"], s["copy_sha256"]);
            assert!(run(&local, &levels, &packet(&comparison, &sample.prior), None).is_err());
            comparison["revision"] = read["revision"].clone();
            let mut rotated = fixture;
            rotated.prior[9] ^= 1;
            install_prior(isolated.path(), &staged, &rotated);
            assert!(
                run(&local, &levels, &packet(&comparison, &[]), Some(out.path()))
                    .unwrap_err()
                    .contains("摘要")
            );
            assert!(fs::read(&staged).unwrap() == raw);
            assert!(fs::read(prior).unwrap() == rotated.prior);
            assert!(run(
                &roots,
                &levels,
                &packet(&header, &sample.prior),
                Some(out.path())
            )
            .is_err());
            for (field, value) in [
                ("/pair/earlier/sha256", json!("0".repeat(64))),
                ("/pair/earlier/modified_ms", json!(source.modified_ms)),
                ("/pair/source/sha256", json!("1".repeat(64))),
                ("/pair/template_key", json!("2".repeat(64))),
                ("/serials", json!([])),
                (
                    "/serials",
                    json!([header["serials"][0], header["serials"][0]]),
                ),
                ("/serials", json!([u32::MAX])),
            ] {
                let mut bad = header.clone();
                *bad.pointer_mut(field).unwrap() = value;
                assert!(
                    run(&roots, &levels, &packet(&bad, &sample.prior), None).is_err(),
                    "{field}"
                );
            }
            let mut changed = sample.prior.clone();
            changed[9] ^= 1;
            assert!(run(&roots, &levels, &packet(&header, &changed), None).is_err());
            header["revision"] = json!("0".repeat(64));
            assert!(run(
                &roots,
                &levels,
                &packet(&header, &sample.prior),
                Some(out.path())
            )
            .is_err());
            assert_eq!(fs::read_dir(out.path()).unwrap().count(), 0);
        }
        header["revision"] = preview["revision"].clone();
        let saved = run(
            &roots,
            &levels,
            &packet(&header, &sample.prior),
            Some(out.path()),
        )
        .unwrap();
        let bytes = fs::read(saved["save_path"].as_str().unwrap()).unwrap();
        assert!(bytes == sample.prior);
        let folder = Path::new(saved["save_path"].as_str().unwrap())
            .parent()
            .unwrap();
        assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
        assert!(saved.get("kept_sources").is_none());
        assert!(crate::save_project::archive::rebuilt_copy(folder)
            .unwrap_err()
            .contains("两份来源"));
        let manifest = fs::read(saved["plan_path"].as_str().unwrap()).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&manifest).unwrap(), *s);
        assert!(!String::from_utf8(manifest)
            .unwrap()
            .contains(&source.profile));
        assert!(source.read(&roots).unwrap() == raw);
    }
    eprintln!("controlled two-file copies: files {count}, changed sides {cells}, unchanged matched layers {kept}");
    assert!(count > 0 && kept > 0);
}
