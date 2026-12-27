//! Object IDs and presentation-only background samples. Only local IDs and
//! known catalog paths are used. Neither a game pointer nor a file path
//! leaves the native process. Unmatched Mods retain the map's anchor marker.
use super::*;

pub(super) fn scene(key: &str) -> Option<&'static str> {
    Some(match key {
        "@scene_sky" => "gfx/level_tiles/BG/sky_day.png",
        "@scene_cave1" => "gfx/level_tiles/tile/background/background1.png",
        "@scene_cave2" => "gfx/level_tiles/tile/background/background2.png",
        "@scene_cave3" => "gfx/level_tiles/tile/background/background3.png",
        "@scene_cave4" => "gfx/level_tiles/tile/background/background4.png",
        _ => return None,
    })
}
pub(super) fn key(id: &str) -> bool {
    id.strip_prefix("@object_").is_some_and(valid_name)
        || scene(id).is_some()
        || super::scene::style(id).is_some()
        || super::scene::gate(id).is_some()
        || super::scene::egg(id).is_some()
}

fn installed(node: roxmltree::Node<'_, '_>, root: &Path) -> Option<Texture> {
    // Confirm both the base identity and the declared artwork. Do not pick
    // unrelated PNGs by partial stem and never display an entire Spine sheet.
    let name = node.attribute("name")?;
    let rig = node.attribute("spine").unwrap_or_default();
    let file = node
        .attribute("file")
        .unwrap_or_default()
        .replace('\\', "/");
    let path = match (name, rig, file.as_str()) {
        ("home", "dwarf_base", _)
            if node.attribute("spine_skin") == Some("skin_normal")
                && node
                    .attribute("properties")
                    .is_some_and(|p| p.split(',').any(|k| k.trim() == "main_portal")) =>
        {
            "gfx/Spine/buildings/dwarf_base/front.png"
        }
        _ => return None,
    };
    texture_file(path, Frame::Icon, root, root)
}

impl Index {
    pub(super) fn index_objects(
        &mut self,
        doc: &roxmltree::Document<'_>,
        root: &Path,
        owner: &Path,
    ) {
        for node in doc
            .root_element()
            .children()
            .filter(|n| n.has_tag_name("item"))
        {
            let Some(id) = node.attribute("name").filter(|s| valid_name(s)) else {
                continue;
            };
            if self.objects.len() >= 8000 {
                break;
            }
            self.scene.item(id, node, owner == root);
            let image = node
                .attribute("file")
                .filter(|v| !v.is_empty())
                .or_else(|| {
                    node.children()
                        .find(|n| n.has_tag_name("images"))?
                        .children()
                        .find(|n| n.has_tag_name("image"))?
                        .attribute("file")
                })
                .and_then(|v| texture_file(v, Frame::Icon, root, owner));
            let original = if owner == root {
                installed(node, root)
            } else {
                None
            };
            let image = original.or(image);
            unique(&mut self.objects, id.to_ascii_lowercase(), image);
        }
    }
}

impl Cache {
    pub(super) fn scenic(&mut self, root: &Path, key: &str, budget: &mut Budget) -> Option<Value> {
        if let Some(result) = self.scenes.render(&self.index.scene, root, key) {
            return Some(result);
        }
        let mut icon = false;
        let mut down = false;
        let src = if let Some(path) = scene(key) {
            let file = texture_file(path, Frame::Icon, root, root)?;
            self.icons.get(&file, budget)?
        } else {
            let id = key.strip_prefix("@object_")?.to_ascii_lowercase();
            // First use an independent scene asset. For animations with no
            // static file, look for a verified matching build or inventory key.
            let direct = self.index.objects.get(&id).and_then(Option::as_ref);
            if id == "home"
                && direct
                    .is_some_and(|t| t.base == root && t.stem == "Spine/buildings/dwarf_base/front")
            {
                let src = home::preview(self, root, budget)?;
                return Some(json!({"name":key,"src":src,"cutout":true,"home":true,"icon":false}));
            }
            let preview = self.index.previews.get(&id).and_then(Option::as_ref);
            let resource = self.index.items.get(&id).and_then(Option::as_ref);
            icon = direct.is_none();
            // Do not substitute a crafting ingredient (e.g. a lighthouse
            // activator) when a known scene cannot be decoded.
            if id == "lighthouse" || self.index.scene.modeled(&id) {
                return None;
            }
            down = matches!(
                id.as_str(),
                "ice_tree" | "home_add" | "scroll_chest" | "octopus_nest" | "parcel"
            );
            direct
                .into_iter()
                .chain(preview)
                .chain(resource)
                .find_map(|t| {
                    let mut t = t.clone();
                    if t.frame == Frame::Image {
                        t.frame = Frame::Icon;
                    }
                    self.icons.get(&t, budget)
                })?
        };
        Some(json!({"name":key,"src":src,"cutout":true,"icon":icon,"down":down}))
    }
}

fn project_with_looks(scan: &Value, looks: &[crate::play_record::SavedLook]) -> Option<Value> {
    if scan["ok"] != true || scan["state"] != "verified" || scan["precise"] != false {
        return None;
    }
    let rows = scan["entities"].as_array()?;
    let objects = rows
        .iter()
        .filter(|o| o["confidence"] == "verified" && o["id"].as_str().is_some_and(valid_name))
        .map(|o| {
            let name = match o["id"].as_str() {
                Some("home") => "主门（主仓库）",
                Some("portal") => "关卡传送门",
                _ => o["name"].as_str().unwrap_or_default(),
            };
            let mut preview = json!({
                "col":o["col"],"row":o["row"],"id":o["id"],"name":name,
                "world_width":o["world_width"],"world_height":o["world_height"]
            });
            if matches!(
                o["id"].as_str(),
                Some("lighthouse" | "portal" | "dragon_egg")
            ) && o["registered"] == true
            {
                if let Some(t) = looks.iter().find(|t| {
                    let a = &t.anchor;
                    o["id"] == a.id
                        && a.serial != 0
                        && a.serial != u32::MAX
                        && o["serial"] == a.serial
                        && o["col"] == a.col
                        && o["row"] == a.row
                }) {
                    if o["id"] == "portal" {
                        preview["gate_parts"] = json!(t.state);
                    } else if o["id"] == "dragon_egg" {
                        preview["egg_stage"] = json!(t.state);
                    } else {
                        preview["tower"] = json!(t.state);
                        preview["region_known"] = json!(t.region_known);
                    }
                    preview["stage_basis"] = json!("save");
                }
            }
            preview
        })
        .collect::<Vec<_>>();
    Some(
        json!({"ok":true,"pid":scan["pid"],"signature":scan["signature"],
        "world_session":scan["world_session"],"objects":objects}),
    )
}

#[cfg(test)]
pub(super) fn project(scan: &Value) -> Option<Value> {
    project_with_looks(scan, &[])
}

#[tauri::command(async)]
pub(crate) fn map_scenery() -> Value {
    let read = || -> Option<Value> {
        let mut p = ctw_memory::LiveProcess::attach(crate::GAME_EXE).ok()?;
        let base = p.base;
        let dims = crate::map_dimensions(&mut p, base).ok()?;
        let scan = crate::world_objects::scan_from(&mut p, dims, Some(false), false).ok()?;
        let has_stages = scan["entities"].as_array()?.iter().any(|o| {
            matches!(
                o["id"].as_str(),
                Some("lighthouse" | "portal" | "dragon_egg")
            ) && o["registered"] == true
        });
        let looks = if has_stages {
            crate::play_record::scene_looks(&mut p, dims).unwrap_or_default()
        } else {
            vec![]
        };
        if !crate::map_source_unchanged(&mut p, base, dims) {
            return None;
        }
        project_with_looks(&scan, &looks)
    };
    read().unwrap_or_else(|| json!({"ok":false,"objects":[]}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tower_uses_only_matching_registered_anchor_in_current_scan() {
        let tower = crate::play_record::SavedLook {
            anchor: ctw_structure::save_objects::Object {
                id: "lighthouse".into(),
                serial: 9,
                marker: 0,
                col: 11,
                row: 6,
                on_map: true,
            },
            state: 5,
            region_known: true,
        };
        let found = json!({"id":"lighthouse","registered":true,"confidence":"verified","col":11,"row":6,"serial":9});
        let mut scan = json!({"ok":true,"state":"verified","precise":false,"entities":[found]});
        let get = |s: &Value| {
            project_with_looks(s, std::slice::from_ref(&tower)).unwrap()["objects"][0].clone()
        };
        let obj = get(&scan);
        assert_eq!(obj["tower"], 5);
        assert_eq!(obj["stage_basis"], "save");
        assert!(obj.get("serial").is_none());
        for (field, value) in [
            ("serial", json!(4)),
            ("col", json!(10)),
            ("row", json!(3)),
            ("registered", json!(false)),
            ("id", json!("shop")),
        ] {
            scan["entities"][0] = found.clone();
            scan["entities"][0][field] = value;
            assert!(get(&scan).get("tower").is_none());
        }
    }
}
