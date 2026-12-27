use super::*;
use serde_json::json;

fn sample() -> (Value, Report) {
    // Top-left map corner. The one-cell perimeter includes (2,2) but not
    // (3,0). Both the selected front and another object share cell zero.
    let mark = json!({"template_key":"2".repeat(64),"label":"tower","scope":"front",
        "can_delete":false,"ownership_confirmed":false,
        "selection":{"scope":"front","area":{"left":0,"right":1,"top":0,"bottom":1},
            "front":1,"inner":0}});
    let map = json!({"picked_room":mark,"clear_segments":1,"steps":[
        {"layer":"front","left":0,"right":0,"top":0,"bottom":0,"filter":{"only":2},"target":65535}
    ]});
    let obj = |id: &str, x: i32, y: i32| json!({"id":id,"col":x,"row":y});
    let target = obj("selected", 1, 1);
    let report = Report {
        width: 4,
        height: 3,
        object_targets: vec![target.clone()],
        objects: json!({"ok":true,"rows":[target,obj("lamp",0,0), obj("camp",1,1),
            obj("inside",0,1),obj("perimeter",2,2),obj("far",3,0),obj("outside",0,-1)]}),
        layers: vec![
            [0, 1, 0, 1, 0, 1],
            [1, 4, 0, 1, 1, 0],
            [2, 4, 5, 0, 0, 128],
            [3, 4, 1, 0, 0, 1],
            [0, 4, 2, 1, 1, 0],
            [0, 4, 10, 1, 1, 0],
            [0, 4, 3, 1, 1, 0],
        ],
        ..Report::default()
    };
    (json!({"plan":{"map":map}}), report)
}

#[test]
fn masks_and_record_keys_define_targets_even_at_map_edges() {
    let (project, mut report) = sample();
    let data = audit(&project, None, &report).unwrap().unwrap();
    // Six in-window layers and five object groups. The selected group
    // appears in both lists, and must only count once.
    assert_eq!(data.counts.iter().sum::<usize>(), 6 + 5);
    assert_eq!(data.counts, [2, 4, 2, 3, 0]);
    assert_eq!(data.overridden, 0);
    assert!(!data.can_delete && !data.ownership_confirmed);
    report.objects = json!({"ok":false,"error":"unknown"});
    assert_eq!(
        audit(&project, None, &report).unwrap().unwrap().counts,
        [2, 2, 1, 2, 0]
    );
    report.layers[0][0] = 1;
    assert!(audit(&project, None, &report).is_err());
}

#[test]
fn later_edits_and_independent_targets_are_never_absorbed_by_the_room() {
    let (mut project, mut report) = sample();
    let map = &mut project["plan"]["map"];
    let verified = map.as_object_mut().unwrap().remove("picked_room").unwrap();
    map["room_source"] = json!({"template_key":"2".repeat(64),"scope":"front"});
    assert!(audit(&project, None, &report).is_err());
    let review = |r: &Report| audit(&project, Some(&verified), r).unwrap().unwrap();
    assert_eq!(review(&report).counts, [1, 2, 4, 3, 1]);
    report.layers[0] = [0, 0, 0, 1, 2, 2];
    assert!(audit(&project, Some(&verified), &report).is_err());
    let step =
        json!({"layer":"front","left":0,"right":0,"top":0,"bottom":0,"filter":"any","target":7});
    project["plan"]["map"]["steps"]
        .as_array_mut()
        .unwrap()
        .push(step);
    let edited = audit(&project, Some(&verified), &report).unwrap().unwrap();
    assert_eq!(edited.counts, [0, 2, 4, 3, 2]);
    assert_eq!(edited.overridden, 1);
    report.layers.remove(0);
    let back = audit(&project, Some(&verified), &report).unwrap().unwrap();
    assert_eq!(back.counts, [0, 2, 4, 3, 1]);
    assert_eq!(back.overridden, 1);
    assert!(audit(&json!({"plan":{"map":null}}), None, &report)
        .unwrap()
        .is_none());
}

#[test]
fn rejects_shifted_masks_duplicate_strokes_and_wrong_sides() {
    let (project, report) = sample();
    for (key, v) in [
        ("target", json!(1)),
        ("layer", json!("inner")),
        ("top", json!(2)),
        ("left", json!(1)),
        ("right", json!(2)),
        ("filter", json!("any")),
    ] {
        let mut damaged = project.clone();
        damaged["plan"]["map"]["steps"][0][key] = v;
        assert!(audit(&damaged, None, &report).is_err(), "{key}");
    }
    let mut damaged = project.clone();
    let map = &mut damaged["plan"]["map"];
    let step = map["steps"][0].clone();
    map["steps"].as_array_mut().unwrap().push(step);
    map["clear_segments"] = json!(2);
    assert!(audit(&damaged, None, &report).is_err());
    let mut broken = project;
    broken["plan"]["map"]["picked_room"]["can_delete"] = json!(true);
    assert!(audit(&broken, None, &report).is_err());
}
