//! Rebuild from the sparse template rows or a numbered preview, independently
//! of layer_review. The comparison uses the world's material names throughout.
use super::*;

pub(super) fn audit(levels: &Path, map: &SaveMap, rooms: &[Value], totals: &mut [usize; 7]) {
    for room in rooms {
        let candidates = room["candidates"].as_array().unwrap();
        totals[0] += usize::from(!candidates.is_empty());
        for c in candidates {
            assert!(room.get("template_key").is_none() && room.get("template").is_none());
            assert!(c.get("mask").is_none() && c.get("expected").is_none());
            assert_eq!(c["bounds"], room["bounds"]);
            let b = &room["bounds"];
            let n = |k: &str| b[k].as_u64().unwrap() as usize;
            let (left, top, w, h) = (n("col"), n("row"), n("width"), n("height"));
            let file = c["file"].as_str().unwrap();
            let bytes = fs::read(levels.join(file)).unwrap();
            let tpl = ctw_structure::template::decode(&bytes).unwrap();
            let mut cells = vec![[None; 2]; w * h];
            if let Some(v) = c["variant"].as_u64() {
                let all = ctw_structure::portal_room::PortalRoom::from_template(&tpl, &bytes)
                    .unwrap()
                    .previews();
                let chosen = &all[v as usize - 1];
                assert_eq!(chosen["width"], w);
                for t in chosen["cells"].as_array().unwrap() {
                    let (pos, f, g): (usize, Option<u16>, Option<u16>) =
                        serde_json::from_value(t.clone()).unwrap();
                    cells[pos] = [f, g];
                }
            } else {
                let [l, t, r, b] = tpl.grid.bounds.map(|v| v as usize);
                assert_eq!([w, h], [r - l + 1, b - t + 1]);
                let stride = tpl.grid.width as usize;
                for &(i, f, g) in &tpl.cells {
                    let x = i as usize % stride - l;
                    let y = i as usize / stride - t;
                    cells[y * w + x] = [f, g];
                }
            }
            let mut counts = [0usize; 5];
            let lines = c["drawing"].as_array().unwrap();
            assert_eq!(lines.len(), h);
            let mut diffs = BTreeSet::new();
            for (y, line) in lines.iter().enumerate() {
                let line = line.as_str().unwrap().as_bytes();
                assert_eq!(line.len(), 2 * w);
                for x in 0..w {
                    let (a, b) = map.tiles[(top + y) * map.width + left + x];
                    let both = cells[y * w + x];
                    for (k, id) in [a, b].into_iter().enumerate() {
                        let tag = match both[k] {
                            Some(s)
                                if map.names.get(&id).is_some_and(|name| {
                                    name.eq_ignore_ascii_case(&tpl.names[&s])
                                }) =>
                            {
                                counts[k] += 1;
                                b'+'
                            }
                            Some(_) => {
                                counts[2] += 1;
                                assert!(diffs.insert((left + x, top + y, k)));
                                b'!'
                            }
                            None if id == u16::MAX => b'.',
                            None => {
                                counts[3 + usize::from(both[1 - k].is_none())] += 1;
                                b'~'
                            }
                        };
                        assert_eq!(line[x * 2 + k], tag, "{file} ({x}, {y}) side {k}");
                    }
                }
            }
            assert_eq!(counts[0] + counts[1], c["matched"]);
            assert_eq!(counts[2], c["differences"].as_array().unwrap().len());
            assert_eq!(counts[3], c["shared_extras"]);
            assert_eq!(counts[4], c["gap_extras"]);
            for d in c["differences"].as_array().unwrap() {
                assert!(diffs.remove(&(
                    d["col"].as_u64().unwrap() as usize,
                    d["row"].as_u64().unwrap() as usize,
                    usize::from(d["layer"] == "inner")
                )));
            }
            assert!(diffs.is_empty());
            totals[1] += 1;
            for (target, n) in totals[2..].iter_mut().zip(counts) {
                *target += n;
            }
        }
    }
}
