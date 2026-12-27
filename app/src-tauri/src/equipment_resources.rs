use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn xml_file_number(name: &str, prefix: &str) -> Option<u64> {
    let name = name.to_ascii_lowercase();
    let suffix = name.strip_prefix(prefix)?.strip_suffix(".xml")?;
    if suffix.is_empty() {
        return Some(0);
    }
    let digits = suffix.strip_prefix('_')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

fn collect_dir(
    dir: &Path,
    prefix: &str,
    mod_key: Option<&str>,
    files: &mut Vec<(u8, String, u64, String, PathBuf)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_type().is_ok_and(|kind| kind.is_file()) {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if let Some(number) = xml_file_number(&name, prefix) {
            files.push((
                u8::from(mod_key.is_some()),
                mod_key.unwrap_or("").to_string(),
                number,
                name,
                entry.path(),
            ));
        }
    }
}

fn insert_resource(
    visit: &mut impl FnMut(String, String, &str),
    name: &str,
    class: &str,
    application: &str,
    properties: &str,
) {
    let name = name.trim().to_lowercase();
    let class = class.trim().to_lowercase();
    if name.is_empty()
        || !matches!(
            class.as_str(),
            "item" | "helmet" | "pick" | "armor" | "weapon" | "boots" | "axe"
        )
        || !application.trim().eq_ignore_ascii_case("equip")
        || properties.split(',').any(|flag| {
            let key = flag.trim().split('=').next().unwrap_or("").trim();
            key.eq_ignore_ascii_case("no_char_inv") || key.eq_ignore_ascii_case("no_inv")
        })
    {
        return;
    }
    visit(name, class, properties);
}

fn merge_xml(text: &str, out: &mut HashMap<String, String>) {
    visit_xml(text, |name, class, _| {
        out.insert(name, class);
    });
}

pub(crate) fn visit_xml(text: &str, mut visit: impl FnMut(String, String, &str)) {
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(doc) = roxmltree::Document::parse(text) {
        for node in doc
            .descendants()
            .filter(|node| node.has_tag_name("resource"))
        {
            insert_resource(
                &mut visit,
                node.attribute("name").unwrap_or(""),
                node.attribute("class").unwrap_or(""),
                node.attribute("application").unwrap_or(""),
                node.attribute("properties").unwrap_or(""),
            );
        }
        return;
    }
    // Some Mod files are not valid XML documents. Only accept actual start
    // tags from the event reader, including when a comment contains a full
    // resource definition. Never scan comment or CDATA text as markup.
    use quick_xml::{events::Event, Reader, XmlVersion};
    let mut reader = Reader::from_str(text);
    reader.config_mut().check_end_names = false;
    loop {
        let tag = match reader.read_event() {
            Ok(Event::Start(tag) | Event::Empty(tag)) if tag.name().as_ref() == "resource" => tag,
            Ok(Event::Eof) | Err(_) => break,
            _ => continue,
        };
        let mut fields = [String::new(), String::new(), String::new(), String::new()];
        let valid = tag.attributes().all(|attr| {
            let Ok(attr) = attr else { return false };
            let index = match attr.key.as_ref() {
                "name" => 0,
                "class" => 1,
                "application" => 2,
                "properties" => 3,
                _ => return true,
            };
            let Ok(value) = attr.normalized_value(XmlVersion::Implicit1_0) else {
                return false;
            };
            fields[index] = value.into_owned();
            true
        });
        if valid {
            let [name, class, application, properties] = fields;
            insert_resource(&mut visit, &name, &class, &application, &properties);
        }
    }
}

pub(super) fn resource_files(root: &Path) -> Vec<PathBuf> {
    numbered_files(root, "craft_resources")
}

pub(crate) fn numbered_files(root: &Path, prefix: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_dir(&root.join("data"), prefix, None, &mut files);
    let mut dirs = vec![root.join("mods")];
    while let Some(dir) = dirs.pop() {
        if dir
            .file_name()
            .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("data"))
        {
            let key = dir.to_string_lossy().to_lowercase();
            collect_dir(&dir, prefix, Some(&key), &mut files);
        }
        if let Ok(entries) = std::fs::read_dir(&dir) {
            dirs.extend(entries.flatten().filter_map(|entry| {
                entry
                    .file_type()
                    .ok()
                    .filter(|kind| kind.is_dir())
                    .map(|_| entry.path())
            }));
        }
    }
    files.sort();
    files.into_iter().map(|entry| entry.4).collect()
}

pub(super) fn load_classes(root: &Path) -> HashMap<String, String> {
    let mut classes = HashMap::new();
    for path in resource_files(root) {
        if let Ok(bytes) = std::fs::read(path) {
            merge_xml(&String::from_utf8_lossy(&bytes), &mut classes);
        }
    }
    classes
}

#[cfg(test)]
mod tests {
    use super::{load_classes, merge_xml, xml_file_number};
    use std::collections::HashMap;

    #[test]
    fn missing_definitions_are_separate_from_duplicate_runtime_names() {
        let classes = HashMap::from([
            ("cap".to_string(), "helmet".to_string()),
            ("goggles".to_string(), "item".to_string()),
            ("boots".to_string(), "boots".to_string()),
        ]);
        let data = crate::group_equipment(
            123,
            true,
            &classes,
            [
                (2, "CAP", Some(0)),
                (3, "cap", None),
                (4, "boots", Some(5)),
                (5, "wood", Some(12)),
            ]
            .into_iter(),
        );
        assert_eq!(data["class_count"], 3);
        assert_eq!(data["by_index"].as_object().unwrap().len(), 3);
        assert_eq!(data["matched_definitions"], 2);
        assert_eq!(data["by_index"]["2"]["quantity"], 0);
        assert_eq!(data["by_index"]["3"]["quantity"], serde_json::Value::Null);
        assert_eq!(data["by_index"]["4"]["quantity"], 5);
        let conflict = crate::group_equipment(
            123,
            true,
            &classes,
            [(2, "cap", Some(1)), (2, "boots", Some(2))].into_iter(),
        );
        assert_eq!(conflict["ok"], false);
        let unknown =
            crate::group_equipment(123, true, &classes, [(2, "cap", Some(-1))].into_iter());
        assert_eq!(
            unknown["by_index"]["2"]["quantity"],
            serde_json::Value::Null
        );
        assert_eq!(data["file_only"].as_array().unwrap().len(), 1);
        assert_eq!(data["file_only"][0]["id"], "goggles");
        assert!(data["file_only"][0].get("value").is_none());
        assert!(data["by_class"].get("item").is_none());
    }

    #[test]
    fn filters_non_equipment_and_hidden_resources_and_applies_overrides() {
        let mut classes = HashMap::new();
        merge_xml(
            r#"<resources>
            <resource name="Sword" class="weapon" application="equip"/>
            <resource name="arrow" class="weapon" application="equip" properties="no_inv=true"/>
            <resource name="blast" class="weapon" application="equip" properties=" no_char_inv "/>
            <resource name="material" class="weapon" application="craft"/>
            <resource name="food" class="food" application="equip"/>
        </resources>"#,
            &mut classes,
        );
        assert_eq!(classes.len(), 1);
        assert_eq!(classes.get("sword").map(String::as_str), Some("weapon"));
        merge_xml("<resources><resource\n name='Sword' application='equip' class='axe'/> &bad;</resources>", &mut classes);
        assert_eq!(classes.get("sword").map(String::as_str), Some("axe"));
    }

    #[test]
    fn malformed_document_keeps_real_entries_but_ignores_inactive_markup() {
        let mut classes = HashMap::new();
        let xml = r#"<root>
          <!-- <resource name="hidden" class="item" application="equip"/> -->
          <![CDATA[ <resource name='text' class='axe' application='equip'/> ]]>
          <resource name='valid' title='x > y' class='helmet' application='equip'/>
          &unknown;
          <!--
          <resource name='valid' class='boots' application='equip'/>
          -->
          <resource name='cap&#50;' class='item' application='equip'/>
          <resource name='invalid' name='duplicate' class='item' application='equip'/>
          <resource-extra name='extra' class='boots' application='equip'/>
          <!-- <resource name='unfinished' class='boots' application='equip'/>"#;
        assert!(roxmltree::Document::parse(xml).is_err());
        merge_xml(xml, &mut classes);
        assert_eq!(
            classes,
            HashMap::from([
                ("valid".to_string(), "helmet".to_string()),
                ("cap2".to_string(), "item".to_string())
            ])
        );
    }

    #[test]
    fn file_names_accept_only_numbered_resource_definitions() {
        let resource_file_number = |s| xml_file_number(s, "craft_resources");
        assert_eq!(resource_file_number("craft_resources.xml"), Some(0));
        assert_eq!(xml_file_number("ITEMS_4.xml", "items"), Some(4));
        assert_eq!(xml_file_number("items_old.xml", "items"), None);
        assert_eq!(resource_file_number("CRAFT_RESOURCES_12.XML"), Some(12));
        assert_eq!(resource_file_number("craft_resources_extra.xml"), None);
        assert_eq!(resource_file_number("craft_resources_1.xml.bak"), None);
    }

    #[test]
    fn numeric_versions_and_nested_mods_override_in_original_order() {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path().join("data");
        let mod_data = temp
            .path()
            .join("mods")
            .join("a")
            .join("nested")
            .join("data");
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&mod_data).unwrap();
        let resource = |class| {
            format!(
            "<resources><resource name='gear' class='{class}' application='equip'/></resources>")
        };
        std::fs::write(base.join("craft_resources.xml"), resource("helmet")).unwrap();
        std::fs::write(base.join("craft_resources_2.xml"), resource("boots")).unwrap();
        std::fs::write(base.join("craft_resources_10.xml"), resource("axe")).unwrap();
        std::fs::write(base.join("craft_resources_extra.xml"), resource("item")).unwrap();
        assert_eq!(
            load_classes(temp.path()).get("gear").map(String::as_str),
            Some("axe")
        );
        std::fs::write(mod_data.join("craft_resources_1.xml"), resource("weapon")).unwrap();
        assert_eq!(
            load_classes(temp.path()).get("gear").map(String::as_str),
            Some("weapon")
        );
    }

    #[test]
    fn installed_game_classes_when_configured() {
        let Ok(root) = std::env::var("CTW_EQUIPMENT_ROOT") else {
            return;
        };
        let classes = load_classes(std::path::Path::new(&root));
        assert!(!classes.is_empty());
        assert!(!classes.contains_key("beholder_snow_breath"));
        assert!(!classes.contains_key("fire_tower_firebreath"));
        let ordered: std::collections::BTreeMap<_, _> = classes.into_iter().collect();
        println!(
            "equipment_count={} sha256={}",
            ordered.len(),
            super::super::sha256_hex(serde_json::to_string(&ordered).unwrap().as_bytes())
        );
    }
}
