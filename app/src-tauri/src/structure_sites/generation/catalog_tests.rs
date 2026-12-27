use super::super::*;
use super::layout::{attachment_kinds, attachment_problems, AttachmentProblem};
use ctw_structure::grid_edit::placement::{footprint, MarkerIssue, ReferenceMarkers};
use ctw_structure::template_objects::Marker;

// One primary reason per file/variant, plus all independent blockers. Repeated
// markers of the same type never inflate a layout count.
#[derive(Default)]
struct Blockers {
    first: Option<&'static str>,
    reasons: BTreeMap<&'static str, BTreeSet<String>>,
}

impl Blockers {
    fn add(&mut self, reason: &'static str, id: &str) {
        self.first.get_or_insert(reason);
        let ids = self.reasons.entry(reason).or_default();
        if !id.is_empty() {
            ids.insert(id.to_owned());
        }
    }

    fn record(&mut self, problem: AttachmentProblem<'_>) {
        use AttachmentProblem::*;
        match problem {
            Record(issue) => self.add(issue.reason, &issue.id),
            Limit(_) => self.add("limit", ""),
            SameCell(m) => self.add("same_cell", &m.id),
            Foreground(m) => self.add("foreground", &m.id),
            Undeclared(m) => self.add("undeclared", &m.id),
        }
    }
}

#[test]
fn audit_keeps_first_failure_and_counts_each_reason_once_per_layout() {
    let mut objects = ReferenceMarkers {
        markers: vec![Marker {
            id: "alien_caterpillar".into(),
            col: 1,
            row: 2,
        }],
        issues: vec![],
        skipped: Default::default(),
    };
    let cells = [(1, 2, None, Some(0))];
    assert_eq!(attachment_kinds(&objects, &cells).unwrap().len(), 1);
    for (reason, note) in [
        ("invalid", "坐标无效"),
        ("outside", "超出"),
        ("duplicate", "重复"),
    ] {
        objects.issues = vec![MarkerIssue {
            record: 3,
            id: "scroll_chest".into(),
            reason,
            pixels: [None; 2],
            relative: None,
        }];
        let message = attachment_kinds(&objects, &cells).unwrap_err();
        assert!(
            message.contains("第 3 条")
                && message.contains("scroll_chest")
                && message.contains(note)
        );
    }
    objects.issues.clear();
    objects.markers.push(Marker {
        id: "unlisted_attachment".into(),
        col: 1,
        row: 2,
    });
    assert!(attachment_kinds(&objects, &cells)
        .unwrap_err()
        .contains("同格"));
    let front = [(1, 2, Some(0), None)];
    let mut blockers = Blockers::default();
    for problem in attachment_problems(&objects, &front) {
        blockers.record(problem);
    }
    blockers.add("unregistered", "unlisted_attachment");
    assert_eq!(blockers.first, Some("foreground"));
    assert_eq!(blockers.reasons.len(), 4);
    assert_eq!(blockers.reasons["foreground"].len(), 2);
    assert_eq!(
        blockers.reasons["same_cell"],
        blockers.reasons["undeclared"]
    );
    let message = attachment_kinds(&objects, &front).unwrap_err();
    assert!(
        message.contains("(1, 2)")
            && message.contains("alien_caterpillar")
            && message.contains("前景")
    );
    objects.markers[1].col = 2;
    objects.markers[1].id = "passage_f".into();
    let message = attachment_kinds(&objects, &cells).unwrap_err();
    assert!(message.contains("passage_f") && message.contains("生成生物"));
}

#[test]
fn repeated_fixture_ids_require_separate_cells_and_still_count_toward_limit() {
    let mut objects = ReferenceMarkers {
        markers: (0..128)
            .map(|col| Marker {
                id: "large_crystal_of_the_main_hall".into(),
                col,
                row: 0,
            })
            .collect(),
        issues: vec![],
        skipped: Default::default(),
    };
    assert_eq!(attachment_kinds(&objects, &[]).unwrap().len(), 1);
    assert!(attachment_kinds(&objects, &[(127, 0, Some(1), None)]).is_err());
    objects.markers.push(Marker {
        col: 128,
        ..objects.markers[0].clone()
    });
    assert!(attachment_kinds(&objects, &[]).unwrap_err().contains("128"));
}

#[test]
#[ignore = "Only inspect installed templates and names in the already-loaded world"]
fn inspect_installed_layouts() {
    let mut p = open().unwrap();
    let (owner, d) = Owner::current(&mut p).unwrap();
    let path = std::path::PathBuf::from(p.image_path().unwrap());
    let root = path.parent().unwrap().join("Levels");
    let names = crate::map_edit::structure_names(&p, d.1).unwrap();
    let mut types = BTreeMap::new();
    let mut rejected = BTreeMap::new();
    let mut total = 0usize;
    let mut fit = 0usize;
    let mut bare = 0;
    let mut bare_with_issues = 0;
    let mut issues = 0;
    let mut anchors = 0;
    let mut obstacles = 0;
    let mut seen_files = 0;
    let mut examples = vec![];
    let mut audits = vec![];
    let mut reviewed = Vec::new();
    let mut old_good = 0;
    let mut excluded = BTreeMap::new();
    for entry in crate::get_structure_catalog()["rows"].as_array().unwrap() {
        let file = entry["file"].as_str().unwrap().to_owned();
        let Some((t, bytes)) = crate::room_templates::checked_file(&root, entry) else {
            rejected.insert(file, "unavailable".to_string());
            continue;
        };
        let first = match footprint(&t, &bytes, 1, &names) {
            Ok(r) => r,
            Err(e) => {
                rejected.insert(file, e);
                continue;
            }
        };
        seen_files += 1;
        for n in 1..=first.variant_count {
            let mut fp = match footprint(&t, &bytes, n, &names) {
                Ok(r) => r,
                Err(e) => {
                    rejected.insert(format!("{file}#{n}"), e);
                    continue;
                }
            };
            total += 1;
            let key = format!("{file}#{n}");
            let capacity = super::attachments::capacity(&file, n);
            if capacity > TOO_MANY {
                assert_eq!(capacity, fp.cells.len(), "{file}");
            }
            if fp.width > d.2 as usize || fp.height > d.3 as usize || fp.cells.len() > capacity {
                if file == "schema_ww.map" {
                    let digest = crate::save_snapshots::digest(&bytes);
                    let report =
                        super::attachments::project(&file, n, &digest, &t, &mut fp).unwrap();
                    assert!(report.reviewed && fp.objects.markers.is_empty());
                    let l = super::Layout {
                        file: file.clone(),
                        name: file.clone(),
                        variant: n,
                        variants: fp.variant_count,
                        width: fp.width,
                        height: fp.height,
                        cells: fp.cells.clone(),
                        markers: vec![],
                        blocked: BTreeSet::new(),
                        issues: 0,
                        token: digest,
                        layer_error: None,
                        object_error: None,
                        modes: Default::default(),
                        report,
                    };
                    super::tests::replay_reviewed(&l, &names);
                    println!(
                        "OVERSIZED_COPY {file} {}x{} {} verified on larger detached grid only",
                        l.width,
                        l.height,
                        l.cells.len()
                    );
                }
                excluded.insert(key, [fp.width, fp.height, fp.cells.len()]);
                continue;
            }
            fit += 1;
            let mut blockers = Blockers::default();
            for problem in attachment_problems(&fp.objects, &fp.cells) {
                blockers.record(problem);
            }
            let checked = attachment_kinds(&fp.objects, &fp.cells);
            assert_eq!(checked.is_ok(), blockers.first.is_none(), "{key}");
            if !fp.objects.issues.is_empty() {
                issues += 1;
            }
            if fp.objects.markers.is_empty() {
                bare += 1;
                bare_with_issues += usize::from(!fp.objects.issues.is_empty());
            }
            let mut ids = BTreeSet::new();
            for o in &fp.objects.markers {
                ids.insert(o.id.clone());
                let occupied = fp
                    .cells
                    .iter()
                    .find(|c| c.0 == o.col && c.1 == o.row)
                    .and_then(|c| c.2)
                    .is_some();
                let a = types.entry(o.id.clone()).or_insert([0usize; 2]);
                a[0] += 1;
                a[1] += occupied as usize;
                anchors += 1;
                obstacles += occupied as usize;
            }
            if let Ok(checked) = checked {
                assert!(checked.into_iter().eq(ids.iter()), "{key}");
            }
            if capacity <= TOO_MANY {
                audits.push((key.clone(), ids, blockers));
            }
            if matches!(
                file.as_str(),
                "room_mine_24.map"
                    | "grotto01.map"
                    | "stone_eater_room_14.map"
                    | "portal.map"
                    | "primal_portal.map"
                    | "mnt_crystal_big_02.map"
                    | "aliens_room_1.map"
                    | "t.map"
            ) && n == 1
            {
                examples.push(json!([
                    file,
                    fp.width,
                    fp.height,
                    fp.cells.len(),
                    fp.objects.markers,
                    fp.objects.issues
                ]));
            }
            let digest = crate::save_snapshots::digest(&bytes);
            let projected = super::attachments::project(&file, n, &digest, &t, &mut fp);
            match projected {
                Ok(report) if report.reviewed => {
                    reviewed.push((file.clone(), n, fp, report, digest))
                }
                Ok(_) => old_good += 1,
                Err(e) => panic!("{key} {e}"),
            }
        }
    }
    println!("catalog files={seen_files} layouts={total} fit={fit} plain={bare} unresolved={issues} anchors={anchors} front={obstacles} plain_with_issues={bare_with_issues}");
    println!("EXAMPLES={}", json!(examples));
    println!("REJECTED={}", json!(rejected));
    println!("EXCLUDED_WIDTH_HEIGHT_CELLS={}", json!(excluded));
    assert_eq!(total, fit + excluded.len());
    crate::special_entities::placement_ready(&p).unwrap();
    let found =
        crate::world_objects::registered_items(&p, d.1, types.keys().map(String::as_str)).unwrap();
    let ids = reviewed.iter().flat_map(|(_, _, fp, report, _)| {
        fp.objects
            .markers
            .iter()
            .map(|m| m.id.as_str())
            .chain(report.repairable.iter().map(|m| m.id.as_str()))
    });
    let available = crate::world_objects::catalog_items(&p, d.1, ids).unwrap();
    let mut full = 0usize;
    let mut partial = 0usize;
    let mut repairable = 0usize;
    let mut moves = 0usize;
    let mut bare_only = 0usize;
    let mut confirmed = 0usize;
    let mut points = 0usize;
    let mut omitted = 0usize;
    let mut merged = 0usize;
    let mut colocated = 0usize;
    let mut pairs = 0usize;
    let mut large = 0usize;
    let mut large_points = 0usize;
    for (file, n, mut fp, mut report, digest) in reviewed {
        let error =
            super::attachments::registered(&mut report, &mut fp.objects.markers, &available).err();
        let state = if fp.cells.len() > TOO_MANY && error.is_none() && report.skipped.is_empty() {
            large += 1;
            large_points += fp.objects.markers.len();
            "large"
        } else if error.is_some() {
            bare_only += 1;
            "tiles"
        } else if report.skipped.is_empty() {
            full += 1;
            "complete"
        } else if !report.repairable.is_empty() && report.repairable.len() == report.skipped.len() {
            repairable += 1;
            moves += report.repairable.len();
            "manual"
        } else {
            partial += 1;
            "partial"
        };
        confirmed += usize::from(report.needs_review() && error.is_none());
        points += fp.objects.markers.len();
        omitted += report.skipped.len();
        merged += report.merged;
        colocated += report.shared;
        pairs += report.paired;
        println!("REVIEW {file}#{n} {state} count={} shared={} pair={} merged={} top={} skipped={} error={:?}",
            fp.objects.markers.len(),report.shared,report.paired,report.merged,report.top,json!(report.skipped),error);
        let l = super::Layout {
            name: file.clone(),
            file,
            variant: n,
            variants: fp.variant_count,
            width: fp.width,
            height: fp.height,
            cells: fp.cells,
            markers: fp.objects.markers,
            blocked: BTreeSet::new(),
            issues: report.skipped.len(),
            token: digest,
            layer_error: None,
            object_error: error,
            modes: Default::default(),
            report,
        };
        super::tests::replay_reviewed(&l, &names);
    }
    println!("REVIEW_RESULTS large={large} large_points={large_points} original={old_good} recovered={full} manual={repairable} moves={moves} partial={partial} tiles={bare_only} confirm={confirmed} points={points} omitted={omitted} merged={merged} shared={colocated} pairs={pairs}");
    assert_eq!(
        old_good + full + partial + repairable + bare_only + large,
        fit
    );
    let mut primary = BTreeMap::new();
    let mut by_reason = BTreeMap::new();
    let original_fit = audits.len();
    let mut complete = 0usize;
    for (key, ids, mut blockers) in audits {
        // Even a layout rejected before registry lookup can have missing IDs.
        for id in ids {
            if !found.contains_key(&id) {
                blockers.add("unregistered", &id);
            }
        }
        let Some(first) = blockers.first else {
            complete += 1;
            continue;
        };
        *primary.entry(first).or_insert(0usize) += 1;
        for &reason in blockers.reasons.keys() {
            *by_reason.entry(reason).or_insert(0usize) += 1;
        }
        println!(
            "BASELINE_BLOCKS_ONLY {key} first={first} reasons={}",
            json!(blockers.reasons)
        );
    }
    assert_eq!(complete + primary.values().sum::<usize>(), original_fit);
    println!("BASELINE_BLOCKS_ONLY_PRIMARY={}", json!(primary));
    println!("BASELINE_BLOCKS_ONLY_OVERLAPPING={}", json!(by_reason));
    println!(
        "baseline anchors-compatible layouts {complete} of {original_fit}, explicit blocks-only {}",
        original_fit - complete
    );
    assert_eq!(complete, old_good);
    assert_eq!(
        old_good + full + partial + repairable + bare_only + large,
        fit
    );
    for (name, [count, occupied]) in types {
        let present = found.contains_key(&name);
        println!("OBJECT {name} x{count} occupied={occupied} registered={present}");
    }
    assert!(owner.require(&mut p).is_ok());
    assert!(fit > 0);
}
