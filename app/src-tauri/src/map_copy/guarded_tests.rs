use super::*;
use ctw_structure::{
    grid_edit::{Filter, Layer},
    save_map, save_objects,
};
use std::collections::BTreeSet;

#[test]
fn guarded_fill_and_clear_keep_every_fixed_cell_and_record() {
    let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
        return;
    };
    let (mut total, mut cells, mut anchors, mut protected, mut rooms) = (0, 0, 0, 0, 0);
    for file in paths.split('|').filter(|v| !v.is_empty()) {
        let bytes = fs::read(file).unwrap();
        let (map, env, objects) = save_objects::decode_environment(&bytes).unwrap();
        let sha = digest(&bytes);
        let fixed = objects
            .objects
            .iter()
            .filter_map(|o| o.anchor())
            .map(|o| o.row * map.width + o.col)
            .collect::<BTreeSet<_>>();
        let name = if file.contains("game2.") {
            "game2.sav"
        } else {
            "game1.sav"
        };
        let base = Stroke {
            layer: Layer::Front,
            left: 0,
            top: 0,
            right: map.width - 1,
            bottom: map.height - 1,
            target: u16::MAX,
            filter: Filter::SkipFixed(None),
        };
        let material = *map.names.keys().next().unwrap();
        let groups = Groups::default();
        assert!(grid_edit::plan_batches(&map, &env, &[base], &groups).is_err());
        assert!(grid_edit::plan_with_objects(
            &map,
            &env,
            &[Stroke {
                layer: Layer::Explored,
                target: 0,
                ..base
            }],
            &groups,
            &objects
        )
        .is_err());
        let mut steps = vec![
            base,
            Stroke {
                layer: Layer::Inner,
                ..base
            },
        ];
        for target in [u16::MAX, material] {
            if target != u16::MAX {
                let add = Stroke {
                    filter: Filter::SkipFixed(Some(u16::MAX)),
                    target,
                    ..base
                };
                steps.extend([
                    add,
                    Stroke {
                        layer: Layer::Inner,
                        ..add
                    },
                ]);
            }
            let (draft, doc, _) =
                prepared(bytes.clone(), name, &sha, &steps, &groups, &[]).unwrap();
            let proof = draft.objects.unwrap();
            assert!(proof.verified);
            assert_eq!(proof.fixed.len(), fixed.len());
            assert_eq!(proof.records, objects.objects.len());
            assert_eq!(proof.rooms, objects.rooms.len());
            assert_eq!((proof.touched_cells, proof.touched_anchors), (0, 0));
            let copy = draft.copy.unwrap();
            assert_eq!(recover_project(&bytes, name, &sha, &doc).unwrap(), copy);
            let (result, new_env) = save_map::decode_copy_environment(&bytes, &copy).unwrap();
            assert_eq!(new_env, env);
            assert_eq!(
                save_objects::decode_derived(&bytes, &copy).unwrap(),
                objects
            );
            for (i, &now) in result.tiles.iter().enumerate() {
                assert_eq!(
                    now,
                    if fixed.contains(&i) {
                        map.tiles[i]
                    } else {
                        (target, target)
                    }
                );
            }
        }
        total += 1;
        cells += map.tiles.len();
        anchors += objects.objects.len();
        protected += fixed.len();
        rooms += objects.rooms.len();
    }
    assert!(total > 0);
    eprintln!("fixed mask: {total} saves, {cells} cells, {anchors} object records, {protected} fixed cells, {rooms} rooms per pass");
}
