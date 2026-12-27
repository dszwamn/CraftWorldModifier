//! Resolve the game's actual block registry once per world. Saved material
//! dictionaries are sparse, and neither inventory IDs nor XML order is a slot.
use super::*;
use ctw_memory::STEAM_27594712;

const TYPES: u32 = 0xe4; // World.m_blockTypes, current Steam data layout
const ID: u32 = 124; // BlockType.Id
const MAX: usize = 16384;
const RECORD: usize = 288 - 124;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Table {
    start: u32,
    len: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Block {
    id: u16,
    name: String,
    parent: Option<u16>,
    complex: u32,
    category: u32,
}

fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn address(p: u32, size: usize) -> bool {
    ctw_game::valid_runtime_pointer(p as i32) && p.checked_add(size as u32).is_some()
}
fn bytes(m: &impl MemorySource, p: u32, n: usize) -> Option<Vec<u8>> {
    if !address(p, n) {
        return None;
    }
    m.read(p, n).ok().filter(|b| b.len() == n)
}
fn table(m: &impl MemorySource, world: u32) -> Option<Table> {
    let v = bytes(m, world.checked_add(TYPES)?, 12)?;
    let (start, end, cap) = (word(&v, 0), word(&v, 4), word(&v, 8));
    let n = end.checked_sub(start)? as usize;
    if n % 4 != 0 || !(1..=MAX).contains(&(n / 4)) || end > cap || !address(start, n) {
        return None;
    }
    Some(Table { start, len: n / 4 })
}
fn read_block(m: &impl MemorySource, p: u32, id: u16, len: usize) -> Option<Block> {
    if !address(p, 288) {
        return None;
    }
    let raw = bytes(m, p + ID, RECORD)?;
    // Name is the game's hash string containing an MSVC short/long string.
    if word(&raw, 0) != id as u32 {
        return None;
    }
    let size = word(&raw, 24) as usize;
    let capacity = word(&raw, 28) as usize;
    if !(1..=127).contains(&size) || capacity < size || capacity > 4096 {
        return None;
    }
    let mut name = if capacity <= 15 {
        raw[8..8 + size + 1].to_vec()
    } else {
        bytes(m, word(&raw, 8), size + 1)?
    };
    if name.pop() != Some(0)
        || !name
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.' | b'\'' | b' '))
    {
        return None;
    }
    let hash = name.iter().fold(5381u32, |h, c| {
        h.wrapping_mul(33)
            .wrapping_add(c.to_ascii_lowercase() as u32)
    });
    if word(&raw, 4) != hash {
        return None;
    }
    let parent = match word(&raw, 268 - ID as usize) {
        u32::MAX => None,
        v if (v as usize) < len && v != id as u32 => Some(v as u16),
        _ => return None,
    };
    let complex = word(&raw, 280 - ID as usize);
    let category = word(&raw, 284 - ID as usize);
    if complex > 4 || category > 1 {
        return None;
    }
    Some(Block {
        id,
        name: String::from_utf8(name).ok()?,
        parent,
        complex,
        category,
    })
}
/// Steam 27594712 ships two children called "bottom" for this one column.
/// Its second middle texture occupies the slot called "trunk..._1" in Levels.
/// Correct the lookup name only when both the live hierarchy and the local
/// texture order agree. Leave any other duplicate unresolved.
fn repair_primal_column(items: &mut BTreeMap<u16, Block>, xml: &str) -> bool {
    const BASE: &str = "primal_collumn_ancient";
    const SEGMENTS: [&str; 4] = [
        "topprimal_collumn_ancient",
        "trunkprimal_collumn_ancient_0",
        "bottomprimal_collumn_ancient",
        "bottomprimal_collumn_ancient",
    ];
    let parents: Vec<_> = items.values().filter(|b| b.name == BASE).collect();
    let [base] = parents.as_slice() else {
        return false;
    };
    if base.complex != 1
        || base.parent.is_some()
        || base.category != 0
        || items
            .values()
            .any(|b| b.name == "trunkprimal_collumn_ancient_1")
        || items.values().filter(|b| b.name == SEGMENTS[2]).count() != 2
    {
        return false;
    }
    let root = base.id;
    let kids: Vec<_> = items.values().filter(|b| b.parent == Some(root)).collect();
    if kids.len() != 4
        || kids.iter().enumerate().any(|(n, b)| {
            b.id as usize != root as usize + 1 + n
                || b.name != SEGMENTS[n]
                || b.category != 0
                || b.complex != 0
        })
    {
        return false;
    }
    let Ok(doc) = roxmltree::Document::parse(xml) else {
        return false;
    };
    let sources: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name("block") && n.attribute("name") == Some(BASE))
        .collect();
    let [block] = sources.as_slice() else {
        return false;
    };
    if block.attribute("type") != Some("column") {
        return false;
    }
    let parts: Vec<_> = block
        .children()
        .filter(|n| n.has_tag_name("collumn"))
        .flat_map(|n| n.children())
        .filter(|n| n.has_tag_name("block"))
        .map(|n| {
            (
                n.attribute("name").unwrap_or(""),
                n.attribute("file")
                    .unwrap_or("")
                    .rsplit('/')
                    .next()
                    .unwrap_or(""),
            )
        })
        .collect();
    if parts
        != [
            ("top", "ancient_collumn_top_01.png"),
            ("trunk", "ancient_column_middle_01.png"),
            ("bottom", "ancient_column_middle_02.png"),
            ("bottom", "ancient_column_bottom_01.png"),
        ]
    {
        return false;
    }
    items.get_mut(&(root + 3)).unwrap().name = "trunkprimal_collumn_ancient_1".into();
    true
}
pub(super) fn structure_names(m: &LiveProcess, world: u32) -> Result<BTreeMap<u16, String>> {
    let mut items = read_table(m, world)?;
    if let Some(path) = m
        .image_path()
        .map(std::path::PathBuf::from)
        .and_then(|p| p.parent().map(|r| r.join("data/blocks_16.xml")))
    {
        if path.metadata().is_ok_and(|m| m.len() < 4_000_000) {
            if let Ok(xml) = std::fs::read_to_string(path) {
                repair_primal_column(&mut items, &xml);
            }
        }
    }
    Ok(items.into_iter().map(|(id, b)| (id, b.name)).collect())
}
fn read_table(m: &impl MemorySource, world: u32) -> Result<BTreeMap<u16, Block>> {
    let header = table(m, world).ok_or("本局方块目录不可用")?;
    let ptrs = bytes(m, header.start, header.len * 4).ok_or("无法读取本局方块列表")?;
    let items: BTreeMap<_, _> = (0..header.len)
        .filter_map(|i| {
            let b = read_block(m, word(&ptrs, i * 4), i as u16, header.len)?;
            Some((b.id, b))
        })
        .collect();
    if table(m, world) != Some(header)
        || bytes(m, header.start, ptrs.len()).as_deref() != Some(&ptrs[..])
    {
        return Err("读取期间方块目录已变化".into());
    }
    if items.is_empty() {
        return Err("本局方块名称暂未识别".into());
    }
    Ok(items)
}

// A catalog entry alone can introduce a new tile only for ordinary single
// blocks. A multi-cell segment or game object must not be fabricated as a tile.
impl Block {
    fn simple(&self, all: &BTreeMap<u16, Block>) -> bool {
        // Names with spaces are reserved level machinery in the current registry.
        !self.name.contains(' ')
            && self.complex == 0
            && self.category == 0
            && self.parent.is_none_or(|id| {
                all.get(&id)
                    .is_some_and(|p| p.complex == 0 && p.category == 0)
            })
    }
}
pub(super) fn ensure_targets(
    m: &impl MemorySource,
    dims: MapDimensions,
    edit: &Editor,
    cells: &[Cell],
) -> Result<()> {
    verify_ids(
        m,
        dims,
        edit,
        cells.iter().flat_map(|c| {
            let added_inner = c.inner.filter(|n| {
                c.expected_inner.is_some_and(|before| *n != before)
                    && !edit.inner_palette.contains(n)
            });
            [Some(c.front), added_inner].into_iter().flatten()
        }),
    )
}
pub(super) fn verify_ids(
    m: &impl MemorySource,
    dims: MapDimensions,
    edit: &Editor,
    ids: impl Iterator<Item = u16>,
) -> Result<()> {
    let extras = ids
        .filter(|id| *id != EMPTY && !edit.palette.contains(id))
        .collect::<BTreeSet<_>>();
    if extras.is_empty() {
        return Ok(());
    }
    let header = table(m, dims.1).ok_or("无法复核方块表，请刷新地图")?;
    for id in extras {
        let fail = || format!("方块 #{id} 不在本局单格目录中，请刷新地图");
        let item = edit
            .registry
            .get(&id)
            .filter(|b| b.simple(&edit.registry))
            .ok_or_else(fail)?;
        if id as usize >= header.len {
            return Err(fail());
        }
        let p = bytes(m, header.start + id as u32 * 4, 4).ok_or_else(fail)?;
        if read_block(m, word(&p, 0), id, header.len).as_ref() != Some(item) {
            return Err("当前方块定义已变化，请刷新地图".into());
        }
    }
    Ok(())
}
pub(super) fn selectable(edit: &Editor, id: u16) -> bool {
    edit.palette.contains(&id)
        || edit
            .registry
            .get(&id)
            .is_some_and(|entry| entry.simple(&edit.registry))
}
pub(super) fn fetch(request: Owner) -> Result<Value> {
    let mut p = connect()?;
    if p.read_only_build() != Some(STEAM_27594712) {
        return Err("当前版本使用已出现的方块".into());
    }
    let (actual, dims) = Owner::current(&mut p)?;
    if request != actual || editor()?.owner.as_ref() != Some(&request) {
        return Err("方块目录所属的地图已更换".into());
    }
    let items = read_table(&p, dims.1)?;
    let translations = crate::item_display_names_in(
        crate::find_game_directory().as_deref(),
        &crate::read_config(),
    );
    let rows: Vec<_> = items
        .values()
        .map(|item| {
            let name = &item.name;
            let fallback = translations.get(&name.to_ascii_lowercase()).unwrap_or(name);
            let (title, group) = crate::map_labels::describe(name, fallback);
            json!({"id":item.id,"name":name,"title":title,"group":group,
            "parent":item.parent,"simple":item.simple(&items)})
        })
        .collect();
    let mut edit = editor()?;
    if edit.owner.as_ref() != Some(&request) || Owner::current(&mut p)? != (actual, dims) {
        return Err("读取期间世界已变化".into());
    }
    edit.registry = items;
    let mut reply = json!({"ok":true,"blocks":rows});
    request.stamp(&mut reply);
    Ok(reply)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_block(id: u16) -> Block {
        Block {
            id,
            name: format!("block_{id}"),
            parent: None,
            complex: 0,
            category: 0,
        }
    }

    #[test]
    fn catalog_is_bound_to_world_and_rejects_missing_or_composite_definitions() {
        let owner = Owner::new(77, "a".into(), "a".repeat(64)).unwrap();
        let mut e = Editor::default();
        e.observe(owner, [0].into_iter());
        let mut part = sample_block(310);
        part.parent = Some(45);
        e.registry.insert(part.id, part);
        assert!(!selectable(&e, 310));
        let mut parent = sample_block(45);
        parent.complex = 2;
        e.registry.insert(parent.id, parent);
        assert!(!selectable(&e, 310));
        e.registry.insert(45, sample_block(45));
        assert!(selectable(&e, 310));
        assert!(!selectable(&e, 65534));
        e.observe(
            Owner::new(77, "a".into(), "b".repeat(64)).unwrap(),
            [0].into_iter(),
        );
        assert!(!selectable(&e, 310));
    }

    #[test]
    fn block_names_require_checked_hash_identity_and_bounded_strings() {
        use ctw_memory::MockMemory;
        const AT: u32 = 0x70000;
        const NAME: u32 = 0x90000;
        for key in [
            "dirt",
            "dirt1_iron",
            "Great Portal",
            "custom_mod_iron_sand_42",
        ] {
            let mut m = MockMemory::new();
            let mut row = vec![0u8; 288];
            let hash = key.bytes().fold(5381u32, |h, b| {
                h.wrapping_mul(33)
                    .wrapping_add(b.to_ascii_lowercase() as u32)
            });
            row[124..128].copy_from_slice(&23u32.to_le_bytes());
            row[128..132].copy_from_slice(&hash.to_le_bytes());
            if key.len() <= 15 {
                row[132..132 + key.len()].copy_from_slice(key.as_bytes());
            } else {
                row[132..136].copy_from_slice(&NAME.to_le_bytes());
                m.map(NAME, format!("{key}\0").into_bytes());
            }
            row[148..152].copy_from_slice(&(key.len() as u32).to_le_bytes());
            row[152..156].copy_from_slice(&(key.len().max(15) as u32).to_le_bytes());
            row[268..272].copy_from_slice(&u32::MAX.to_le_bytes());
            m.map(AT, row);
            let id = read_block(&m, AT, 23, 45).unwrap();
            assert_eq!(id.name, key);
            assert!(read_block(&m, AT, 24, 45).is_none());
            m.write(AT + 128, &0u32.to_le_bytes()).unwrap();
            assert!(read_block(&m, AT, 23, 45).is_none());
            m.write(AT + 128, &hash.to_le_bytes()).unwrap();
            m.write(AT + 148, &5000u32.to_le_bytes()).unwrap();
            assert!(read_block(&m, AT, 23, 45).is_none());
        }
    }

    #[test]
    #[ignore = "Read current block names in a loaded world, no changes"]
    fn current_registry() {
        let mut p = connect().unwrap();
        assert_eq!(p.read_only_build(), Some(STEAM_27594712));
        let (owner, dims) = Owner::current(&mut p).unwrap();
        let t = table(&p, dims.1).expect("table");
        let r = read_table(&p, dims.1);
        eprintln!(
            "registered {} / valid {:?}",
            t.len,
            r.as_ref().map(|a| a.len())
        );
        let items = r.unwrap();
        let raw = p
            .read_bytes(dims.0, (dims.2 * dims.3) as usize * 32)
            .unwrap();
        let tiles = raw
            .chunks_exact(32)
            .map(|b| {
                (
                    u16::from_le_bytes([b[0], b[1]]),
                    u16::from_le_bytes([b[2], b[3]]),
                )
            })
            .collect::<Vec<_>>();
        let names = crate::save_map::lookup(&tiles, dims.2 as usize).names;
        let agree = names
            .iter()
            .filter(|(id, name)| {
                items
                    .get(id)
                    .is_some_and(|b| b.name.eq_ignore_ascii_case(name))
            })
            .count();
        eprintln!(
            "matched saved grid {agree}/{} names, primary kinds {:?}",
            names.len(),
            (0..=4)
                .map(|c| items.values().filter(|v| v.complex == c).count())
                .collect::<Vec<_>>()
        );
        assert_eq!(names.len(), agree);
        editor()
            .unwrap()
            .observe(owner.clone(), tiles.iter().map(|c| c.0));

        let translations = crate::item_display_names(&crate::read_config());
        let mut missing_names = vec![];
        let mut groups = BTreeMap::new();
        for it in items.values().filter(|v| v.simple(&items)) {
            let (name, group) = crate::map_labels::describe(
                &it.name,
                translations
                    .get(&it.name.to_ascii_lowercase())
                    .unwrap_or(&it.name),
            );
            if name.is_ascii() {
                missing_names.push(it.name.clone())
            }
            *groups.entry(group).or_insert(0) += 1;
        }
        eprintln!(
            "simple {:?}, untranslated {} e.g. {:?}",
            groups,
            missing_names.len(),
            missing_names.iter().take(12).collect::<Vec<_>>()
        );
        let used = tiles
            .iter()
            .map(|c| c.0)
            .filter(|id| *id != EMPTY)
            .collect::<BTreeSet<_>>();
        let usable = items
            .values()
            .filter(|it| it.simple(&items) || used.contains(&it.id))
            .count();
        let registry = fetch(owner.clone()).unwrap();
        assert_eq!(registry["blocks"].as_array().unwrap().len(), items.len());
        eprintln!(
            "visible {}, eligible {}, current names missing {:?}",
            used.len(),
            usable,
            missing_names
                .iter()
                .filter(|k| names.values().any(|v| v == *k))
                .collect::<Vec<_>>()
        );

        assert_eq!(Owner::current(&mut p).unwrap().0, owner);
        assert!(items.len() > 1000);
        // Exercise the real catalog guard but only ever mutate a private copy of
        // a single cell, including targets not already placed in this world.
        let mut e = Editor::default();
        e.observe(owner.clone(), used.iter().copied());
        e.registry = items;
        let mut overlay = ctw_memory::MockMemory::new();
        overlay.map(dims.0, raw[..BYTES].to_vec());
        let from = tiles[0].0;
        let ids = e
            .registry
            .values()
            .filter(|b| b.simple(&e.registry) && !used.contains(&b.id))
            .map(|b| b.id)
            .collect::<Vec<_>>();
        for &to in &ids {
            let put = Cell {
                front: to,
                expected_front: from,
                ..Cell::default()
            };
            ensure_targets(&p, dims, &e, std::slice::from_ref(&put)).unwrap();
            e.run(&mut overlay, dims, &[put], false).unwrap();
            let back = Cell {
                front: from,
                expected_front: to,
                ..Cell::default()
            };
            e.run(&mut overlay, dims, &[back], true).unwrap();
            assert_eq!(overlay.read(dims.0, BYTES).unwrap(), &raw[..BYTES]);
        }
        eprintln!("unseen targets tested on private cell: {}", ids.len());
    }
}

#[cfg(test)]
#[test]
fn same_named_column_segments_require_both_live_family_and_texture_order() {
    let mut items = BTreeMap::new();
    let mut xml = String::from("<block type='column' name='primal_collumn_ancient'><collumn>");
    for (n, (name, file, alias)) in [
        ("top", "ancient_collumn_top_01", "topprimal_collumn_ancient"),
        (
            "trunk",
            "ancient_column_middle_01",
            "trunkprimal_collumn_ancient_0",
        ),
        (
            "bottom",
            "ancient_column_middle_02",
            "bottomprimal_collumn_ancient",
        ),
        (
            "bottom",
            "ancient_column_bottom_01",
            "bottomprimal_collumn_ancient",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let id = 417 + n as u16;
        items.insert(
            id,
            Block {
                id,
                name: alias.into(),
                category: 0,
                parent: Some(416),
                complex: 0,
            },
        );
        xml.push_str(&format!("<block name='{name}' file='column/{file}.png'/>"));
    }
    items.insert(
        416,
        Block {
            id: 416,
            name: "primal_collumn_ancient".into(),
            category: 0,
            parent: None,
            complex: 1,
        },
    );
    xml.push_str("</collumn></block>");
    let mut foreign = items.clone();
    foreign.get_mut(&419).unwrap().parent = None;
    assert!(!repair_primal_column(&mut foreign, &xml));
    assert!(!repair_primal_column(
        &mut items,
        &xml.replace("middle_02", "bottom_01")
    ));
    assert!(repair_primal_column(&mut items, &xml));
    assert_eq!(items[&419].name, "trunkprimal_collumn_ancient_1");
    assert_eq!(items[&420].name, "bottomprimal_collumn_ancient");
    assert!(!repair_primal_column(&mut items, &xml));
}
