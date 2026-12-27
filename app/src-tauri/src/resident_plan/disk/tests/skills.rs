use super::*;
use std::fs;

#[test]
fn configured_skill_add_and_missing_references_are_bound_to_this_save() {
    if std::env::var_os("CTW_CHECK_SAVE_GRIDS").is_none() {
        return;
    }
    let _isolated = crate::test_saves::isolated();
    let roots = crate::save_roots();
    let dir = tempfile::tempdir().unwrap();
    let mut totals = [0usize; 6];
    let mut formats = BTreeSet::new();
    let mut checked_unknown = false;
    for path in crate::save_map::paths(&roots) {
        let raw = fs::read(&path).unwrap();
        let src = source(&path, &raw);
        let roster = residents::decode(&raw).unwrap();
        let Some(first) = roster.first() else {
            continue;
        };
        let read = Read::current(&src, first.serial).unwrap();
        let stamp = read.snapshot().unwrap()["stamp"]
            .as_str()
            .unwrap()
            .to_owned();
        totals[0] += 1;
        let mut success = false;
        for (id, _) in PERSONAL_SKILL_TITLES {
            if read.frame.skills.contains_key(id) {
                continue;
            }
            let exists = roster.iter().any(|r| r.skills.iter().any(|s| s.id == id));
            if exists && success || !exists && checked_unknown {
                continue;
            }
            let plan = Plan {
                skills: vec![(id.to_owned(), Some(0.))],
                equipment: vec![],
            };
            let draft = copy::Candidate::build(&src, &read, &plan);
            if !exists {
                let err = draft.err().unwrap();
                assert!(err.contains("没有可参考"), "{err}");
                let result = preview_saved_resident_plan(
                    src.clone(),
                    first.serial,
                    stamp.clone(),
                    Some(plan),
                    None,
                );
                assert!(result["ok"] == true && result.get("copy").is_none());
                assert!(result["copy_blocked"]
                    .as_str()
                    .unwrap()
                    .contains("没有可参考"));
                checked_unknown = true;
                totals[1] += 1;
                continue;
            }
            let candidate = match draft {
                Err(e) if e.contains("附属值不一致") => {
                    totals[2] += 1;
                    continue;
                }
                other => other.unwrap().unwrap(),
            };
            let doc = candidate.summary()["document"].clone();
            assert_eq!(doc["format"], "ctw-resident-copy/3");
            assert_eq!(doc["length_delta"], 13 + id.len());
            assert_eq!(doc["changes"][0]["before"], Value::Null);
            assert_eq!(doc["changes"][0]["after"].as_f64(), Some(0.));
            let result = candidate.export(&roots, &src, dir.path(), true).unwrap();
            let base = Path::new(result["save_path"].as_str().unwrap())
                .parent()
                .unwrap();
            assert!(candidate.verify(base, &src).unwrap());
            assert!(fs::read(base.join("original").join(src.file())).unwrap() == raw);
            let output = fs::read(result["save_path"].as_str().unwrap()).unwrap();
            assert!(crate::save_project::archive::rebuilt_copy(base).unwrap() == output);
            let manifest = fs::read_to_string(result["project_path"].as_str().unwrap()).unwrap();
            assert_eq!(
                copy::Candidate::import(&src, &read, &manifest).unwrap(),
                plan
            );
            let mut altered = doc.clone();
            altered["changes"][0]
                .as_object_mut()
                .unwrap()
                .remove("before");
            assert!(copy::Candidate::import(&src, &read, &altered.to_string()).is_err());
            let mut after = residents::decode(&output).unwrap();
            let added = after[0].skills.pop().unwrap();
            assert_eq!((added.id, added.value), (id.to_owned(), 0.));
            assert_eq!(roster, after);
            assert_eq!(output.len(), raw.len() + id.len() + 13);
            assert!(src.read(&roots).unwrap() == raw);
            let merged = crate::save_project::preview_save_project(
                src.clone(),
                Some(
                    serde_json::from_value(
                        json!({"residents":[doc],"inventory":null,"map":null,"technology":[]}),
                    )
                    .unwrap(),
                ),
                None,
            );
            assert_eq!(merged["ok"], true, "{merged}");
            assert_eq!(merged["project"]["copy_sha256"], digest(&output));
            formats.insert((crate::read_u32_at(&raw, 0).unwrap(), src.file().to_owned()));
            totals[3] += 1;
            totals[4] += usize::from(src.file() == "game2.sav");
            success = true;
        }
        totals[5] += usize::from(!success);
    }
    eprintln!("skill add: files/no reference/conflicting reference/added/secondary/no fit {totals:?}, {formats:?}");
    assert!(totals[1] > 0 && totals[3] > 0);
}
