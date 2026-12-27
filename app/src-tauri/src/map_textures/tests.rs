use super::*;

fn png_bytes(w: u32, h: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![];
    let mut enc = png::Encoder::new(&mut bytes, w, h);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(data).unwrap();
    writer.finish().unwrap();
    bytes
}

fn budget() -> Budget {
    Budget {
        bytes: MAX_PNG,
        pixels: MAX_PIXELS,
    }
}

fn unpack(item: &Value) -> Tile {
    let payload = item["src"]
        .as_str()
        .unwrap()
        .strip_prefix("data:image/png;base64,")
        .unwrap();
    let bytes = STANDARD.decode(payload).unwrap();
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!(
        (info.width, info.height, info.color_type),
        (32, 32, png::ColorType::Rgba)
    );
    assert_eq!(pixels.len(), 32 * 32 * 4);
    pixels
}

fn names(ids: &[&str]) -> Vec<String> {
    requested(ids.iter().map(|s| s.to_string()).collect())
}

#[test]
fn accepts_only_bounded_distinct_names() {
    assert_eq!(
        names(&["", "Dirt", "dirt", "a/b", r"b\c", "a:b", "..", "%mod%", "雪", "stone", "dirt\0"]),
        ["Dirt", "stone"]
    );
    assert_eq!(
        requested((0..90).map(|n| format!("id_{n}")).collect()).len(),
        64
    );
    assert!(requested(vec!["x".repeat(97)]).is_empty());
    assert_eq!(
        map_block_tiles(vec!["../gfx/file.png".into()]),
        json!({"ok":true,"tiles":[]})
    );
}

#[test]
fn water_keys_are_exact_and_do_not_alias_block_names() {
    assert_eq!(
        names(&[
            "water",
            "@water_lv1",
            "@water_lv1",
            "@water_lv0",
            "@water_lv6",
            "@water_lv1.png",
            "@water_../lv1",
            "@water_full/other",
            "@water_surface",
            "@water_gradient",
            "@water_full",
        ]),
        [
            "water",
            "@water_lv1",
            "@water_surface",
            "@water_gradient",
            "@water_full",
        ]
    );
    assert!(!valid_name("@water_lv1"));
    assert!(!safe_component("@water_surface"));
}

#[test]
fn water_previews_preserve_alpha_and_only_use_fixed_local_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let dir = root.join("gfx/level_tiles/tile/Water");
    fs::create_dir_all(&dir).unwrap();
    let layers = [
        ("@water_lv1", "lv1"),
        ("@water_lv2", "lv2"),
        ("@water_lv3", "lv3"),
        ("@water_lv4", "lv4"),
        ("@water_lv5", "lv5"),
        ("@water_surface", "lv5_up"),
        ("@water_gradient", "bg_gradient"),
        ("@water_full", "bg_full"),
    ];
    let mut cache = Cache::default();
    let keys = layers.map(|(key, _)| key);
    for (i, (_, stem)) in layers.iter().enumerate() {
        let rgba = [i as u8, 80, 130, 100 + i as u8];
        fs::write(
            dir.join(format!("{stem}.png")),
            png_bytes(1, 10, png::ColorType::Rgba, &rgba.repeat(10)),
        )
        .unwrap();
    }
    let result = cache.render(root, names(&keys));
    let tiles = result["tiles"].as_array().unwrap();
    assert_eq!(tiles.len(), layers.len());
    for (i, item) in tiles.iter().enumerate() {
        assert_eq!(item["name"], keys[i]);
        assert_eq!(item["cutout"], true);
        assert_eq!(
            unpack(item),
            [i as u8, 80, 130, 100 + i as u8].repeat(SIDE * SIDE)
        );
    }
    assert_eq!(cache.thumbs.len(), layers.len());
    assert_eq!(cache.render(root, names(&keys)), result);

    // Missing/corrupt layers must not fall through to numbered variants,
    // craft icons or an unrelated mod-defined "water" block.
    fs::rename(dir.join("lv1.png"), dir.join("lv11.png")).unwrap();
    fs::write(dir.join("lv5_up.png"), b"bad png").unwrap();
    fs::create_dir(root.join("data")).unwrap();
    fs::write(
        root.join("data/blocks.xml"),
        r#"<root><block name="water" file="gfx/level_tiles/tile/Water/lv2.png"/></root>"#,
    )
    .unwrap();
    let mixed = cache.render(
        root,
        names(&["water", "@water_lv1", "@water_surface", "@water_full"]),
    );
    assert_eq!(mixed["tiles"].as_array().unwrap().len(), 2);
    assert_eq!(mixed["tiles"][0]["name"], "water");
    assert_eq!(mixed["tiles"][1]["name"], "@water_full");
}

#[test]
fn imports_overrides_conflicts_and_cycles() {
    let root = Path::new("game");
    let mut idx = Index::default();
    idx.parse(
        r#"<root>
        <!-- <block name="ghost" file="gfx/no"/> -->
        <block name="dirt" file="gfx\earth"><childs>
          <block name="iron" file="gfx\ore"/>
          <block name="gold" file="gfx\gold"/>
        </childs></block>
        <block name="dirt_2" file="gfx/two"><childs import_from="dirt">
          <block name="iron" file="gfx/other"/>
        </childs></block>
        <block name="a" file="gfx/a"><childs import_from="b"/></block>
        <block name="b" file="gfx/b"><childs import_from="a"/></block>
        <block name="mixed" file="gfx/a"/><block name="mixed" file="gfx/b"/>
        <block name="tree"><file path="gfx/log.png"/></block>
        </root>"#,
        root,
        &root.join("data/blocks.xml"),
    );
    for id in [
        "ghost",
        "iron",
        "mixed",
        "a_iron",
        "b_missing",
        "uninstalled_dirt_iron",
        "tree_gold",
    ] {
        assert!(idx.lookup(id).is_none(), "{id}");
    }
    let (base, layer) = idx.lookup("dirt_2_iron").unwrap();
    assert_eq!(base.stem, "two");
    assert_eq!(layer.unwrap().stem, "other");
    assert_eq!(idx.lookup("dirt_2_gold").unwrap().1.unwrap().stem, "gold");
    assert_eq!(idx.lookup("GOLD").unwrap().0.stem, "gold");
    assert_eq!(idx.lookup("tree").unwrap().0.stem, "log");
}

#[test]
fn xml_cannot_select_an_arbitrary_file() {
    let root = Path::new("game");
    for file in [
        "../gfx/stone",
        r"C:\gfx\stone",
        "//server/gfx/a",
        "gfx/../../a",
        "gfx//remote",
        "gfx/%2e%2e/x",
        "gfx/a.png:stream",
        "gfx/x.jpg",
        "%mod%/../gfx/a",
        "gfx/a/./b",
        "gfx/CON.png",
        "gfx/aux/wood",
        "gfx/com1.png",
        "data/pic",
    ] {
        let mut idx = Index::default();
        idx.parse(
            &format!(r#"<root><block name="x" file="{file}"/></root>"#),
            root,
            &root.join("mods/example/data/blocks.xml"),
        );
        assert!(idx.lookup("x").is_none(), "{file}");
    }
}

#[test]
fn segments_use_actual_names_and_parent_atlas() {
    let root = Path::new("game");
    let mut idx = Index::default();
    idx.parse(
        r#"<root>
        <block name="wall_mine" atlas="gfx/mine.png" atlas_element="block"><wall>
          <block name="top" atlas_element="corner_left"/>
          <block name="trunk" atlas_element="ceiling"/>
        </wall></block>
        <block name="collumn_ancient" file="gfx/column"><collumn>
          <block name="trunk" file="gfx/first"/><block name="trunk" file="gfx/second"/>
        </collumn></block>
        </root>"#,
        root,
        &root.join("data/blocks.xml"),
    );
    assert!(idx.lookup("top").is_none());
    assert!(idx.lookup("trunkwall_mine_1").is_none());
    assert_eq!(idx.lookup("topwall_mine").unwrap().0.stem, "mine");
    assert_eq!(
        idx.lookup("trunkwall_mine_0")
            .unwrap()
            .0
            .frame
            .rect(512, 256),
        Some((0, 200, 100, 56))
    );
    assert_eq!(
        idx.lookup("trunkcollumn_ancient_1").unwrap().0.stem,
        "second"
    );
}

#[test]
fn numbered_files_and_transparent_ore_round_trip() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for dir in ["data", "gfx", "mods/example/data", "mods/example/gfx"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(root.join("data/blocks.xml"), r#"<root>
      <block name="dirt" file="gfx\earth"><childs><block name="iron" file="gfx\ore"/></childs></block>
      <block name="sand" file="gfx/earth.png"/>
    </root>"#).unwrap();
    fs::write(
        root.join("mods/example/data/blocks_extra.xml"),
        r#"<root>
      <!------- MOD ------->
      <block name="custom_land" file="%mod%\gfx\local.png"><childs import_from="dirt"/></block>
    </root>"#,
    )
    .unwrap();
    fs::write(
        root.join("gfx/earth1.png"),
        png_bytes(1, 1, png::ColorType::Rgb, &[200, 0, 0]),
    )
    .unwrap();
    fs::write(
        root.join("gfx/ore.png"),
        png_bytes(1, 1, png::ColorType::Rgba, &[0, 0, 200, 128]),
    )
    .unwrap();
    fs::write(
        root.join("mods/example/gfx/local.png"),
        png_bytes(1, 1, png::ColorType::Grayscale, &[40]),
    )
    .unwrap();
    let mut cache = Cache::default();
    let result = cache.render(
        root,
        names(&["dirt", "sand", "dirt_iron", "custom_land_iron", "other"]),
    );
    let items = result["tiles"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(items[2]["name"], "custom_land_iron");
    assert_eq!(unpack(&items[0]), [200, 0, 0, 255].repeat(1024));
    assert_eq!(unpack(&items[1]), [100, 0, 100, 255].repeat(1024));
    assert_eq!(unpack(&items[2]), [20, 20, 120, 255].repeat(1024));
    assert_eq!(cache.thumbs.len(), 3);
    fs::remove_file(root.join("gfx/ore.png")).unwrap();
    assert_eq!(
        cache.render(root, names(&["dirt_iron"]))["tiles"],
        json!([])
    );
    fs::write(root.join("mods/mods.txt"), "0;example;disabled").unwrap();
    assert_eq!(
        cache.render(root, names(&["custom_land"]))["tiles"],
        json!([])
    );
}

#[test]
fn cache_tracks_replacements_and_never_keeps_source_pixels() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("data")).unwrap();
    fs::create_dir(root.join("gfx")).unwrap();
    let xml = root.join("data/blocks.xml");
    let png = root.join("gfx/rock.png");
    fs::write(&xml, r#"<root><block name="rock" file="gfx/rock"/></root>"#).unwrap();
    fs::write(
        &png,
        png_bytes(128, 128, png::ColorType::Grayscale, &[55; 16384]),
    )
    .unwrap();
    let mut cache = Cache::default();
    let first = cache.render(root, names(&["rock"]));
    assert_eq!(unpack(&first["tiles"][0]), [55, 55, 55, 255].repeat(1024));
    assert_eq!(cache.thumbs.values().next().unwrap().len(), 4096);
    assert!(cache.render(root, names(&["rock"])) == first);
    fs::write(&png, png_bytes(1, 1, png::ColorType::Rgb, &[10, 20, 30])).unwrap();
    let updated = cache.render(root, names(&["rock"]));
    assert_eq!(unpack(&updated["tiles"][0]), [10, 20, 30, 255].repeat(1024));
    fs::write(
        &xml,
        r#"<root><block name="renamed" file="gfx/rock"/></root>"#,
    )
    .unwrap();
    let changed = cache.render(root, names(&["rock", "renamed"]));
    assert_eq!(changed["tiles"].as_array().unwrap().len(), 1);
    assert_eq!(changed["tiles"][0]["name"], "renamed");
    fs::remove_file(&xml).unwrap();
    assert_eq!(cache.render(root, names(&["renamed"]))["tiles"], json!([]));
    assert!(cache.thumbs.is_empty());
}

#[test]
fn crops_known_atlas_and_averages_opaque_samples_only() {
    let mut atlas = vec![0u8; 512 * 256];
    for row in atlas.chunks_exact_mut(512).take(100) {
        row[..100].fill(150);
    }
    let bytes = png_bytes(512, 256, png::ColorType::Grayscale, &atlas);
    assert_eq!(
        decode(&bytes, Frame::atlas("block").unwrap(), &mut budget()).unwrap(),
        [150, 150, 150, 255].repeat(1024)
    );
    assert!(decode(&bytes, Frame::atlas("column_base").unwrap(), &mut budget()).is_none());
    assert!(Frame::atlas("unknown").is_none());
    let bytes = png_bytes(
        64,
        1,
        png::ColorType::GrayscaleAlpha,
        &[255, 0, 40, 255].repeat(32),
    );
    assert_eq!(
        decode(&bytes, Frame::Image, &mut budget()).unwrap(),
        [40, 40, 40, 128].repeat(1024)
    );
}

#[test]
fn handles_indexed_transparency_and_sixteen_bit_png() {
    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, 2, 1);
    enc.set_color(png::ColorType::Indexed);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_palette(vec![200, 0, 0, 0, 255, 0]);
    enc.set_trns(vec![0, 125]);
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&[0, 1]).unwrap();
    writer.finish().unwrap();
    let pixels = decode(&bytes, Frame::Image, &mut budget()).unwrap();
    assert_eq!(&pixels[..4], &[0, 0, 0, 0]);
    assert_eq!(&pixels[124..128], &[0, 255, 0, 125]);

    let mut bytes = Vec::new();
    let mut enc = png::Encoder::new(&mut bytes, 1, 1);
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Sixteen);
    let mut writer = enc.write_header().unwrap();
    writer.write_image_data(&[120, 20]).unwrap();
    writer.finish().unwrap();
    assert_eq!(
        decode(&bytes, Frame::Image, &mut budget()).unwrap(),
        [120, 120, 120, 255].repeat(1024)
    );
}

#[test]
fn resource_previews_need_an_unambiguous_build_target_and_a_registered_block() {
    let root = Path::new("game");
    let mut index = Index::default();
    index.parse(
        r#"<root>
     <resource name="unused" file="gfx/nope" />
     <resource name="kitchen" build="stove" file="gfx/hot" />
     <resource name="unregistered" build="missing" file="gfx/missing" />
     <resource name="lamp" build="torch" file="gfx/lantern"/>
     <resource name="custom" build="torch" file="gfx/disagrees"/>
     <resource name="sand" build="sand" file="gfx/incorrect"/>
   </root>"#,
        root,
        &root.join("data/craft_resources.xml"),
    );
    index.parse(
        r#"<root>
     <block name="stove" item="kitchen"/><block name="unused"/>
     <block name="torch"/><block name="sand" file="gfx/tile"/>
   </root>"#,
        root,
        &root.join("data/blocks.xml"),
    );
    assert_eq!(index.lookup("stove").unwrap().0.stem, "hot");
    assert_eq!(index.lookup("sand").unwrap().0.stem, "tile");
    for name in ["torch", "unused", "missing", "kitchen"] {
        assert!(index.lookup(name).is_none());
    }
}

#[test]
fn skips_corrupt_empty_and_oversized_input() {
    assert!(decode(b"not a png", Frame::Image, &mut budget()).is_none());
    let clear = png_bytes(1, 1, png::ColorType::Rgba, &[255, 0, 0, 0]);
    assert!(decode(&clear, Frame::Image, &mut budget()).is_none());
    let wide = png_bytes(2049, 1, png::ColorType::Grayscale, &[1; 2049]);
    assert!(decode(&wide, Frame::Image, &mut budget()).is_none());
    let normal = png_bytes(1, 1, png::ColorType::Grayscale, &[1]);
    assert!(decode(&normal[..normal.len() - 12], Frame::Image, &mut budget()).is_none());
    let mut limited = Budget {
        bytes: MAX_PNG,
        pixels: 0,
    };
    assert!(decode(&normal, Frame::Image, &mut limited).is_none());
    let tmp = tempfile::NamedTempFile::new().unwrap();
    tmp.as_file().set_len(MAX_PNG as u64 + 1).unwrap();
    assert!(stamp(tmp.path().to_owned(), MAX_PNG).is_none());
}

// Explicitly read only catalog and texture files. No runtime discovery, game
// process, save data, persistent cache or image output is needed.
#[test]
#[ignore = "requires local CraftTheWorld data and gfx"]
fn local_block_tiles_summary() {
    let root = std::env::var_os("CTW_TILE_GAME_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Steam\steamapps\common\CraftTheWorld"));
    assert!(root.join("data/blocks.xml").is_file());
    let water = names(&[
        "@water_lv1",
        "@water_lv2",
        "@water_lv3",
        "@water_lv4",
        "@water_lv5",
        "@water_surface",
        "@water_gradient",
        "@water_full",
    ]);
    let result = Cache::default().render(&root, water.clone());
    let previews = result["tiles"].as_array().unwrap();
    assert_eq!(previews.len(), water.len());
    for (item, key) in previews.iter().zip(water) {
        assert_eq!(item["name"], key);
        let pixels = unpack(item);
        if key != "@water_full" {
            assert!(pixels.chunks_exact(4).any(|p| (1..255).contains(&p[3])));
        }
    }
    let ids = names(&[
        "bed",
        "kitchen_wood",
        "basilisk_pet_house",
        "torch_ancient1",
        "torch_ancient2",
        "glowing_growth_green_03",
        "glowing_growth_green_02",
        "glowing_growth_green_01",
        "growth_wheat",
        "topmaple_tree",
        "trunkmaple_tree_0",
        "bottommaple_tree",
        "blueberries_bush",
        "dirt",
        "dirt1",
        "dirt2",
        "dirt_under",
        "dirt_iron",
        "dirt1_iron",
        "dirt2_under_iron",
        "iron",
        "dirt_coal",
        "dirt_silver",
        "dirt_gold",
        "dirt_mithril",
        "dirt_diamond",
        "dirt_water_spawn",
        "stone",
        "stone_china",
        "granite",
        "sand",
        "water",
        "water3",
        "water4",
        "snow",
        "ice",
        "lava",
        "rock",
        "block_land_01",
        "block_stone_01_iron",
        "primal_block_01_copper",
        "block_01_gold",
        "dirt_insdes",
        "dirt_insdes_iron",
        "service_boss1_spawner",
        "topwall_mine",
        "trunkwall_mine_0",
        "topcollumn_ancient",
        "trunkcollumn_ancient_1",
        "bottomladder_ancient",
        "middle_leftpoor_wall_broken_02",
        "trunkcolumn_prop_broken_0",
        "pillarforest_elves_bridge",
        "topforest_elves_roof",
        "block_obsidian",
        "uninstalled_mod_iron",
    ]);
    let result = Cache::default().render(&root, ids.clone());
    let tiles = result["tiles"].as_array().unwrap();
    let hits: Vec<_> = tiles
        .iter()
        .map(|item| {
            let _ = unpack(item);
            item["name"].as_str().unwrap()
        })
        .collect();
    let missing: Vec<_> = ids
        .iter()
        .filter(|id| !hits.contains(&id.as_str()))
        .collect();
    eprintln!(
        "map_block_tiles {}/{} hits={hits:?} skipped={missing:?}",
        hits.len(),
        ids.len()
    );
    assert!(!hits.contains(&"uninstalled_mod_iron"));
    for id in [
        "bed",
        "kitchen_wood",
        "basilisk_pet_house",
        "torch_ancient1",
        "torch_ancient2",
        "glowing_growth_green_03",
        "glowing_growth_green_02",
        "glowing_growth_green_01",
        "growth_wheat",
        "topmaple_tree",
        "trunkmaple_tree_0",
        "bottommaple_tree",
        "blueberries_bush",
        "dirt",
        "dirt_iron",
        "dirt1_iron",
        "stone",
        "granite",
        "water",
        "sand",
    ] {
        assert!(hits.contains(&id), "missing {id}");
    }
    let tile = |id: &str| unpack(tiles.iter().find(|item| item["name"] == id).unwrap());
    let dirt = tile("dirt");
    let iron = tile("dirt_iron");
    assert!(iron != dirt, "ore did not change the dirt preview");
    assert!(
        iron != tile("dirt1_iron"),
        "imported ore lost its parent background"
    );
    assert!(iron.chunks_exact(4).all(|pixel| pixel[3] == 255));
}

fn icon_names(ids: &[&str]) -> Vec<String> {
    icons::requested(ids.iter().map(|id| id.to_string()).collect())
}

fn unpack_icon(result: &Value, name: &str) -> (u32, u32, Tile) {
    let src = result["icons"][name]
        .as_str()
        .unwrap_or_else(|| panic!("missing {name}"));
    let bytes = STANDARD
        .decode(src.strip_prefix("data:image/png;base64,").unwrap())
        .unwrap();
    let mut reader = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    reader.finish().unwrap();
    assert!((1..=128).contains(&info.width) && (1..=128).contains(&info.height));
    assert_eq!(info.color_type, png::ColorType::Rgba);
    assert_eq!(pixels.len(), (info.width * info.height * 4) as usize);
    assert!(pixels.chunks_exact(4).any(|p| p[3] != 0));
    (info.width, info.height, pixels)
}

#[test]
fn item_icons_keep_request_spelling_and_separate_map_tiles() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for dir in ["data", "gfx", "mods/example/data", "mods/example/gfx"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    fs::write(
        root.join("data/craft_resources.xml"),
        r#"<root>
        <resource name="wood" file="gfx\craft_log"><file path="gfx/tile"/></resource>
        <resource name="spare" file="gfx/tile.png"/>
        <resource name="torch" build="light" file="gfx/craft_log.png"/>
    </root>"#,
    )
    .unwrap();
    fs::write(
        root.join("data/craft_resources_16.xml"),
        r#"<root>
        <resource name="Wood" file="gfx/craft_log.png"/>
        <resource name="New_Years_shelf" file="gfx/New_Year's_shelf_icon.png"/>
        <resource name="vase" file="gfx/vase_f05.png_icon.png"/>
    </root>"#,
    )
    .unwrap();
    fs::write(
        root.join("data/blocks.xml"),
        r#"<root>
        <block name="wood" file="gfx/tile.png"/><block name="light"/>
        <resource name="unregistered" file="gfx/tile.png"/>
    </root>"#,
    )
    .unwrap();
    fs::write(
        root.join("mods/example/data/craft_resources.xml"),
        r#"<root>
        <!------- MOD ------->
        <resource name="Custom" file="%mod%\gfx\craft_log.png"/>
    </root>"#,
    )
    .unwrap();
    let pixels = vec![12, 23, 34, 255, 60, 70, 80, 90];
    fs::write(
        root.join("gfx/craft_log.png"),
        png_bytes(2, 1, png::ColorType::Rgba, &pixels),
    )
    .unwrap();
    for file in [
        "gfx/tile.png",
        "gfx/New_Year's_shelf_icon.png",
        "gfx/vase_f05.png_icon.png",
        "mods/example/gfx/craft_log.png",
    ] {
        fs::write(
            root.join(file),
            png_bytes(1, 1, png::ColorType::Grayscale, &[33]),
        )
        .unwrap();
    }
    let mut cache = Cache::default();
    let result = cache.render_icons(
        root,
        icon_names(&[
            "Wood",
            "WOOD",
            "Wood",
            "light",
            "unregistered",
            "unknown_mod",
        ]),
    );
    assert_eq!(result["ok"], true);
    assert_eq!(result["icons"].as_object().unwrap().len(), 2);
    assert_eq!(result["icons"]["Wood"], result["icons"]["WOOD"]);
    assert_eq!(unpack_icon(&result, "Wood"), (2, 1, pixels));
    assert_eq!(cache.icons.len(), 1);
    assert!(cache.thumbs.is_empty());
    let tiles = cache.render(root, names(&["wood", "light"]));
    assert_eq!(unpack(&tiles["tiles"][0]), [33, 33, 33, 255].repeat(1024));
    assert_eq!(&unpack(&tiles["tiles"][1])[..4], &[12, 23, 34, 255]);
    let extra = icon_names(&["custom", "new_years_shelf", "VASE"]);
    let more = cache.render_icons(root, extra.clone());
    for id in extra {
        assert_eq!(unpack_icon(&more, &id), (1, 1, vec![33, 33, 33, 255]));
    }
    fs::write(root.join("mods/mods.txt"), "0;example;disabled").unwrap();
    assert_eq!(
        cache.render_icons(root, icon_names(&["Custom"])),
        json!({"ok":true,"icons":{}})
    );
    assert_eq!(cache.icons.len(), 0);
}

#[test]
fn item_icons_skip_unsafe_ambiguous_missing_and_invalid_sources() {
    let empty = json!({"ok":true,"icons":{}});
    assert_eq!(
        item_icons(vec![
            "".into(),
            "../wood".into(),
            "@water_lv1".into(),
            "x".repeat(97)
        ]),
        empty
    );
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("data")).unwrap();
    fs::create_dir(root.join("gfx")).unwrap();
    for file in [
        "gfx/ok.png",
        "gfx/other.png",
        "gfx/numbered1.png",
        "outside.png",
        "gfx/unknown.png",
    ] {
        fs::write(
            root.join(file),
            png_bytes(1, 1, png::ColorType::Rgb, &[1, 2, 3]),
        )
        .unwrap();
    }
    fs::write(root.join("gfx/bad.png"), b"broken").unwrap();
    fs::write(
        root.join("gfx/clear.png"),
        png_bytes(1, 1, png::ColorType::Rgba, &[0; 4]),
    )
    .unwrap();
    fs::write(
        root.join("data/craft_resources.xml"),
        r#"<root>
        <!-- <resource name="hidden" file="gfx/ok.png"/> -->
        <resource name="mixed" file="gfx/ok"/><resource name="MIXED" file="gfx/other"/>
        <resource name="escape" file="gfx/../outside.png"/>
        <resource name="absent" file="gfx/absent.png"/>
        <resource name="sequence" file="gfx/numbered"/>
        <resource name="empty" file=""><file path="gfx/ok"/></resource>
        <resource name="corrupt" file="gfx/bad"/><resource name="transparent" file="gfx/clear"/>
    </root>"#,
    )
    .unwrap();
    fs::write(
        root.join("data/craft_resources_backup.xml"),
        r#"<root><resource name="backup" file="gfx/ok"/></root>"#,
    )
    .unwrap();
    for file in [
        "gfx/CON.png_icon.png",
        "gfx/../x.png_icon.png",
        "gfx/x.jpg.png",
        "gfx/x.png:foo",
        "gfx/dir'/ok.png",
        "%mod%/gfx/ok.png",
    ] {
        assert!(
            texture_file(file, Frame::Icon, root, root).is_none(),
            "{file}"
        );
    }
    let ids = icon_names(&[
        "hidden",
        "mixed",
        "escape",
        "absent",
        "sequence",
        "empty",
        "corrupt",
        "transparent",
        "unknown",
        "backup",
    ]);
    assert_eq!(Cache::default().render_icons(root, ids), empty);
}

#[test]
fn item_icons_scale_without_stretching_or_transparent_fringes() {
    let source = [255, 0, 0, 0, 20, 80, 120, 255].repeat(128 * 128);
    let png = png_bytes(256, 128, png::ColorType::Rgba, &source);
    let (w, h, pixels) = decode_preview(&png, Frame::Icon, &mut budget()).unwrap();
    assert_eq!((w, h), (128, 64));
    assert_eq!(pixels, [20, 80, 120, 128].repeat(128 * 64));
    assert_eq!(icons::size(1, 2048), (1, 128));
    assert_eq!(icons::size(100, 200), (64, 128));
    assert_eq!(icons::size(58, 33), (58, 33));
}

#[test]
fn item_icons_bound_batches_and_cache_and_refresh_changed_files() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("data")).unwrap();
    fs::create_dir(root.join("gfx")).unwrap();
    let xml = root.join("data/craft_resources.xml");
    let mut doc = String::from("<root>");
    let ids: Vec<_> = (0..=icons::CAPACITY).map(|i| format!("test_{i}")).collect();
    let gray = png_bytes(1, 1, png::ColorType::Grayscale, &[120]);
    for id in &ids {
        doc.push_str(&format!(r#"<resource name="{id}" file="gfx/{id}"/>"#));
        fs::write(root.join(format!("gfx/{id}.png")), &gray).unwrap();
    }
    doc.push_str("</root>");
    fs::write(&xml, doc).unwrap();
    let mut cache = Cache::default();
    let first = cache.render_icons(root, icons::requested(ids.clone()));
    assert_eq!(first["icons"].as_object().unwrap().len(), 48);
    assert!(first["icons"]["test_47"].is_string() && first["icons"]["test_48"].is_null());
    assert_eq!(cache.icons.len(), 48);
    for batch in ids[48..].chunks(icons::BATCH) {
        let result = cache.render_icons(root, icons::requested(batch.to_vec()));
        assert_eq!(result["icons"].as_object().unwrap().len(), batch.len());
    }
    assert_eq!(cache.icons.len(), icons::CAPACITY);
    let last = ids.last().unwrap();
    let file = root.join(format!("gfx/{last}.png"));
    let rgb = png_bytes(2, 1, png::ColorType::Rgb, &[1, 2, 3, 4, 5, 6]);
    assert_ne!(rgb.len(), gray.len());
    fs::write(&file, rgb).unwrap();
    let updated = cache.render_icons(root, icon_names(&[last]));
    assert_eq!(
        unpack_icon(&updated, last),
        (2, 1, vec![1, 2, 3, 255, 4, 5, 6, 255])
    );
    fs::remove_file(file).unwrap();
    assert_eq!(
        cache.render_icons(root, icon_names(&[last]))["icons"],
        json!({})
    );
    fs::write(
        xml,
        r#"<root><resource name="renamed" file="gfx/test_0"/></root>"#,
    )
    .unwrap();
    let replaced = cache.render_icons(root, icon_names(&["renamed", "test_0"]));
    assert_eq!(replaced["icons"].as_object().unwrap().len(), 1);
    assert_eq!(replaced["icons"]["renamed"], first["icons"]["test_0"]);
    assert_eq!(cache.icons.len(), 1);
}

#[test]
fn item_icons_installed_previews_require_exact_native_definitions() {
    let root = Path::new("game");
    let mut index = Index::default();
    for (table, xml) in [
        (
            "craft_resources_4.xml",
            r#"<root>
          <resource name="magic_tree" build="magic_tree" file="gfx/GrottoesDLC/spine/magic_tree/magic_tree копия.png"/>
          <resource name="glowing_liana1" build="glowing_liana1"/>
        </root>"#,
        ),
        (
            "craft_resources_11.xml",
            r#"<root>
          <resource name="alien_spaceshuttle" build="alien_spaceshuttle" file="gfx/UFO_DLC/spine/environment/space_shuttle/space_shuttle.png"/>
        </root>"#,
        ),
        (
            "craft_resources_13.xml",
            r#"<root>
          <resource name="goblin_airship" build="goblin_airship" file="gfx/Spine/environment/airship_goblin/airship_tex1.png"/>
        </root>"#,
        ),
        (
            "craft_resources_16.xml",
            r#"<root>
          <resource name="primal_red_crystal" dlc="primalcraft_dlc"/>
          <resource name="primal_red_crystal_01" dlc="primalcraft_dlc"/>
          <resource name="primal_red_crystal_02" dlc="primalcraft_dlc"/>
          <resource name="primal_liana" build="other"/>
          <resource name="primal_liana_green" build="primal_liana_green" file="gfx/custom.png"/>
          <resource name="primal_traider" build="primal_traider" file="gfx/../bad"/>
        </root>"#,
        ),
    ] {
        index.parse(xml, root, &root.join("data").join(table));
    }
    let mod_xml = r#"<root><resource name="blueberries_bush" build="blueberries_bush"/></root>"#;
    index.parse(
        mod_xml,
        root,
        &root.join("mods/test/data/craft_resources_10.xml"),
    );
    for (name, stem) in [
        ("magic_tree", "GrottoesDLC/spine/magic_tree/magic_tree"),
        ("alien_spaceshuttle", "ui/icons/events/spaceshuttle"),
        ("goblin_airship", "ui/icons/events/airship_goblin"),
        (
            "primal_red_crystal",
            "PrimalCraftDLC/item_icons/primal_red_crystal_icon",
        ),
        (
            "primal_red_crystal_01",
            "PrimalCraftDLC/blocks/primal_red_crystal_01",
        ),
        ("primal_liana_green", "custom"),
    ] {
        assert_eq!(index.items[name].as_ref().unwrap().stem, stem);
    }
    for name in [
        "blueberries_bush",
        "glowing_liana1",
        "primal_liana",
        "primal_traider",
        "primal_red_crystal_02",
    ] {
        assert!(index.items[name].is_none(), "{name}");
    }
}

#[test]
fn item_icons_door_frames_validate_sheet_and_cache_separately() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("data")).unwrap();
    let dir = root.join("gfx/MonstersDLC/spine/environment/sand_room_door");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        root.join("data/craft_resources_1.xml"),
        r#"<root>
      <resource name="sand_room_door" build="sand_room_door"/>
      <resource name="sand_rune_door" build="sand_rune_door"/>
      <resource name="whole" file="gfx/MonstersDLC/spine/environment/sand_room_door/room_door.png"/>
    </root>"#,
    )
    .unwrap();
    let mut sheet = vec![20u8; 440 * 200];
    for row in sheet.chunks_exact_mut(440).skip(9) {
        row[105..199].fill(120);
    }
    let file = dir.join("room_door.png");
    fs::write(
        &file,
        png_bytes(440, 200, png::ColorType::Grayscale, &sheet),
    )
    .unwrap();
    let mut cache = Cache::default();
    let result = cache.render_icons(root, icon_names(&["whole", "SAND_ROOM_DOOR"]));
    assert_eq!(unpack_icon(&result, "whole").0, 128);
    assert_eq!(
        unpack_icon(&result, "SAND_ROOM_DOOR"),
        (63, 128, [120, 120, 120, 255].repeat(63 * 128))
    );
    assert_eq!(cache.icons.len(), 2);
    let rune = cache.index.items["sand_rune_door"].as_ref().unwrap().frame;
    assert_eq!(rune.rect(512, 512), Some((0, 70, 254, 442)));
    assert!(rune.rect(511, 512).is_none());
    fs::write(file, png_bytes(1, 1, png::ColorType::Grayscale, &[20])).unwrap();
    assert_eq!(
        cache.render_icons(root, icon_names(&["sand_room_door"]))["icons"],
        json!({})
    );
}

// Only use a caller-provided installation or the known local game directory.
// Never invoke process discovery, read save data or write image files here.
fn local_icon_root() -> PathBuf {
    let root = std::env::var_os("CTW_TILE_GAME_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"D:\Steam\steamapps\common\CraftTheWorld"));
    assert!(root.join("data/craft_resources.xml").is_file());
    root
}

#[test]
#[ignore = "requires local CraftTheWorld base and expansion data and gfx"]
fn local_item_icons_samples() {
    let root = local_icon_root();
    let mut cache = Cache::default();
    let mut samples = vec![
        ("WoOd", "level_tiles/craft_res/craft_log", 58, 33),
        ("mithril", "level_tiles/craft_res/mfrl", 54, 49),
        (
            "HAND_FLARE",
            "HighlandDLC/item_icons/hand_flare_icon",
            64,
            64,
        ),
        ("Copper", "PrimalCraftDLC/item_icons/copper_icon", 64, 58),
        (
            "enemys_rage",
            "WonderWoodDLC/item_icons/enemy's_rage_icon_large",
            128,
            128,
        ),
        (
            "vase_f05",
            "WonderWoodDLC/item_icons/vase_f05.png_icon",
            64,
            64,
        ),
        (
            "new_years_shelf",
            "Common2425/item_icons/New_Year's_shelf_icon",
            64,
            33,
        ),
    ];
    let mod_table = root.join("mods/checkmate/data/craft_resources.xml");
    if catalogs(&root).iter().any(|f| f.path == mod_table) {
        samples.push(("gravestonetree", "item_icons/gravestonetree", 74, 76));
    }
    let mut ids: Vec<_> = samples.iter().map(|s| s.0).collect();
    ids.extend(["wood", "uninstalled_mod_test_item"]);
    let result = cache.render_icons(&root, icon_names(&ids));
    for &(id, stem, width, height) in &samples {
        let texture = cache.index.items[&id.to_ascii_lowercase()]
            .as_ref()
            .unwrap();
        assert_eq!(texture.stem, stem, "{id}");
        let (w, h, pixels) = unpack_icon(&result, id);
        assert_eq!((w, h), (width, height), "{id}");
        assert!(
            pixels.chunks_exact(4).any(|p| p[3] < 255),
            "{id} lost alpha"
        );
    }
    assert_eq!(result["icons"]["wood"], result["icons"]["WoOd"]);
    assert!(result["icons"]["uninstalled_mod_test_item"].is_null());
    assert_eq!(cache.icons.len(), samples.len());
}

#[test]
#[ignore = "read-only checks for shipped DLC previews and door atlas frames"]
fn local_item_icons_recovered() {
    let root = local_icon_root();
    let expected = [
        ("alien_spaceshuttle", 100, 100),
        ("goblin_airship", 100, 100),
        ("magic_tree", 64, 64),
        ("blueberries_bush", 32, 32),
        ("big_plant_missile", 32, 32),
        ("primal_liana", 52, 121),
        ("primal_liana_green", 127, 128),
        ("primal_traider", 128, 86),
        ("primal_red_crystal", 64, 64),
        ("primal_red_crystal_", 64, 64),
        ("primal_red_crystal_01", 128, 128),
        ("sand_room_door", 63, 128),
        ("sand_rune_door", 74, 128),
    ];
    let ids = expected.iter().map(|row| row.0.to_string()).collect();
    let result = Cache::default().render_icons(&root, icons::requested(ids));
    for (id, width, height) in expected {
        let (w, h, _) = unpack_icon(&result, id);
        assert_eq!((w, h), (width, height), "{id}");
    }
}

#[test]
#[ignore = "read-only coverage of local CraftTheWorld item PNGs in batches of 48"]
fn local_item_icons_summary() {
    use quick_xml::{events::Event, Reader, XmlVersion};
    let root = local_icon_root();
    // Count native names independently, including entries without a file or
    // with conflicting definitions. Attribute each distinct ID to its first table.
    let mut ids = std::collections::BTreeMap::<String, usize>::new();
    for file in catalogs(&root)
        .into_iter()
        .filter(|f| icons::is_catalog(&f.path))
    {
        let group = if file.path.parent().and_then(Path::parent) != Some(root.as_path()) {
            2
        } else if file
            .path
            .file_name()
            .unwrap()
            .eq_ignore_ascii_case("craft_resources.xml")
        {
            0
        } else {
            1
        };
        let data = file.read().unwrap();
        let mut reader = Reader::from_str(std::str::from_utf8(&data).unwrap());
        loop {
            match reader.read_event().unwrap() {
                Event::Start(tag) | Event::Empty(tag) if tag.name().as_ref() == "resource" => {
                    if let Some(name) = tag.try_get_attribute("name").unwrap() {
                        let id = name.normalized_value(XmlVersion::Implicit1_0).unwrap();
                        ids.entry(id.to_ascii_lowercase()).or_insert(group);
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
    }
    let ids: Vec<_> = ids.into_iter().collect();
    let mut cache = Cache::default();
    let mut totals = [0usize; 3];
    let mut hits = [0usize; 3];
    let mut missing = Vec::new();
    for batch in ids.chunks(icons::BATCH) {
        let names = icons::requested(batch.iter().map(|(id, _)| id.clone()).collect());
        let result = cache.render_icons(&root, names);
        assert_eq!(result["ok"], true);
        for (id, group) in batch {
            totals[*group] += 1;
            if result["icons"][id].is_string() {
                let _ = unpack_icon(&result, id);
                hits[*group] += 1;
            } else {
                missing.push(id);
            }
        }
        assert!(cache.icons.len() <= icons::CAPACITY);
    }
    let report = |group: &str, count: usize, total: usize| {
        if total > 0 {
            let pct = count as f64 * 100.0 / total as f64;
            eprintln!("item_icons {group} {count}/{total} ({pct:.2}%)");
        }
    };
    for (i, group) in ["base", "expansions", "mods"].iter().enumerate() {
        report(group, hits[i], totals[i]);
    }
    report("total", hits.iter().sum(), ids.len());
    eprintln!("item_icons skipped={missing:?}");
    assert!(hits[0] > 0 && hits[1] > 0);
}

#[test]
#[ignore = "Only reads the active world, the local XML catalogs and PNG thumbnails"]
fn current_map_art() {
    let root = crate::find_game_directory().unwrap();
    let mut p = ctw_memory::LiveProcess::attach(crate::GAME_EXE).unwrap();
    let base = p.base;
    let dims = crate::map_dimensions(&mut p, base).unwrap();
    let map = crate::runtime_checks::read_layers(&mut p, base, dims).unwrap();
    let names = crate::map_edit::structure_names(&p, dims.1).unwrap();
    let objects = crate::world_objects::scan_map_world_objects(Some(false));
    let panel = scenery::map_scenery();
    println!(
        "EGG {}/{} bound",
        panel["objects"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["egg_stage"] == 3)
            .count(),
        panel["objects"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|o| o["id"] == "dragon_egg")
            .count()
    );
    assert_eq!(panel["ok"], true);
    assert_eq!(panel["world_session"], objects["world_session"]);
    for obj in panel["objects"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|o| o["id"] == "lighthouse")
    {
        println!("TOWER {obj}");
    }
    for obj in panel["objects"].as_array().unwrap() {
        if matches!(obj["id"].as_str(), Some("home" | "portal")) {
            println!("GATE {obj}");
        }
    }
    let result =
        Cache::default().render(&root, vec!["@object_home".into(), "@object_portal".into()]);
    let pair = result["tiles"].as_array().unwrap();
    assert_eq!(pair.len(), 2);
    assert_eq!(pair[0]["home"], true);
    assert_ne!(pair[1]["home"], true);
    assert_ne!(pair[0]["src"], pair[1]["src"]);
    let png = STANDARD
        .decode(pair[0]["src"].as_str().unwrap().split_once(',').unwrap().1)
        .unwrap();
    let mut reader = png::Decoder::new(Cursor::new(png)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let out = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((out.width, out.height), (128, 54));
    let coverage = |xs: std::ops::Range<usize>, ys: std::ops::Range<usize>| {
        ys.map(|y| {
            xs.clone()
                .filter(|&x| pixels[4 * (128 * y + x) + 3] > 80)
                .count()
        })
        .sum::<usize>()
    };
    // Raised crest above the opening, both posts, and flanking storage.
    assert!(coverage(54..76, 0..14) > 110);
    assert!(coverage(43..54, 16..31) > 45);
    assert!(coverage(76..87, 16..31) > 45);
    // The right storage box is behind the arch. Its sloping lid is
    // visible through the right of the opening in the normal idle pose.
    assert!(coverage(58..62, 22..28) < 5);
    assert!(coverage(66..72, 26..34) > 36);
    assert!(coverage(12..40, 38..50) > 90 && coverage(88..114, 36..49) > 90);
    println!(
        "SCENE {} entries; {} valid",
        objects["count"],
        panel["objects"].as_array().unwrap().len()
    );
    let mut blocks = std::collections::BTreeMap::new();
    let mut placed = std::collections::BTreeMap::new();
    let mut inner = std::collections::BTreeMap::new();
    for (front, w2) in map.front.iter().zip(map.w2) {
        for k in [*front, w2] {
            if let Some(n) = names.get(&(k as u16)) {
                *blocks.entry(n.clone()).or_insert(0usize) += 1;
            }
        }
        if *front == 65535 {
            if let Some(n) = names.get(&(w2 as u16)) {
                *inner.entry(n.clone()).or_insert(0usize) += 1;
            }
        }
    }
    for item in objects["entities"].as_array().expect("object snapshot") {
        let id = item["id"].as_str().unwrap();
        *placed.entry(format!("@object_{id}")).or_insert(0usize) += 1;
    }
    let mut cache = Cache::default();
    for (kind, ids) in [("terrain", blocks), ("inner", inner), ("object", placed)] {
        let mut all = 0;
        let mut count = 0;
        let mut hit = 0;
        let mut missing = vec![];
        for selected in ids.keys().cloned().collect::<Vec<_>>().chunks(32) {
            let tiles = cache.render(&root, requested(selected.to_vec()));
            for key in selected {
                all += ids[key];
                if tiles["tiles"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|t| t["name"] == *key)
                {
                    count += ids[key];
                    hit += 1;
                } else {
                    missing.push((key.clone(), ids[key]));
                }
            }
        }
        println!(
            "ART {kind}: {hit}/{} types {count}/{all} entries, missing {missing:?}",
            ids.len()
        );
        if kind == "object" {
            println!("OBJECTS {ids:?}");
        }
    }
}

#[test]
fn scene_scans_only_supply_verified_visuals() {
    let o = json!({"col":1,"row":2,"id":"dragon_egg","confidence":"verified","name":"龙蛋","address":"excluded","world_width":60.0,"world_height":60.0});
    let mut scan = json!({"ok":true,"state":"verified","precise":false,"pid":1,"signature":"s","world_session":"a","entities":[o,
         {"id":"../different","confidence":"verified"},{"id":"moved","confidence":"estimated"}]});
    let result = scenery::project(&scan).unwrap();
    assert_eq!(result["objects"].as_array().unwrap().len(), 1);
    assert!(result["objects"][0].get("address").is_none());
    scan["precise"] = json!(true);
    assert!(scenery::project(&scan).is_none());
    assert_eq!(
        names(&[
            "@object_dragon_egg",
            "@object_../test",
            "@scene_sky",
            "@scene_sky.png",
            "@scene_cave1",
            "@object_",
            "@scene_cave9"
        ]),
        ["@object_dragon_egg", "@scene_sky", "@scene_cave1"]
    );
}

#[test]
fn tower_keys_do_not_allow_unbuilt_lights_aliases_or_paths() {
    assert_eq!(
        names(&[
            "@gate_0", "@gate_7", "@gate_30", "@gate_31", "@gate_32", "@gate_00", "@gate_+0",
            "@gate_.."
        ]),
        ["@gate_0", "@gate_7", "@gate_30", "@gate_31"]
    );
    assert_eq!(
        names(&[
            "@tower_0",
            "@tower_7",
            "@tower_8",
            "@tower_15",
            "@tower_16",
            "@tower_23",
            "@tower_30",
            "@tower_31",
            "@tower_32",
            "@tower_01",
            "@tower_../",
            "@tower_-1"
        ]),
        [
            "@tower_0",
            "@tower_7",
            "@tower_15",
            "@tower_16",
            "@tower_23",
            "@tower_31"
        ]
    );
}

#[test]
#[ignore = "Installed local world graphics only. No process or save access."]
fn installed_world_artwork() {
    let root = crate::find_game_directory().unwrap();
    let mut cache = Cache::default();
    let mut ids: Vec<_> = crate::SPECIAL_ENTITY_DEFINITIONS
        .iter()
        .map(|row| format!("@object_{}", row.0))
        .collect();
    ids.extend(["@object_parcel", "@object_goblin_airship"].map(str::to_owned));
    ids.sort();
    ids.dedup();
    let mut missing = Vec::new();
    let mut counts = [0; 3];
    for chunk in ids.chunks(4) {
        let data = cache.render(&root, requested(chunk.to_vec()));
        for key in chunk {
            let Some(pic) = data["tiles"]
                .as_array()
                .unwrap()
                .iter()
                .find(|t| t["name"] == *key)
            else {
                missing.push(key.as_str());
                continue;
            };
            assert_ne!(
                pic["icon"], true,
                "{key} must not use an inventory surrogate"
            );
            let url = pic["src"].as_str().unwrap();
            let bytes = STANDARD.decode(url.split_once(',').unwrap().1).unwrap();
            let info = png::Decoder::new(Cursor::new(bytes)).read_info().unwrap();
            assert!(
                (1..=128).contains(&info.info().width) && (1..=128).contains(&info.info().height)
            );
            let model = pic["model"] == true;
            if model {
                assert!(pic["layers"].as_u64().unwrap() > 0);
                assert!(pic["size"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .all(|n| n.as_f64().unwrap() > 0.));
            }
            counts[if model {
                0
            } else if pic["home"] == true {
                1
            } else {
                2
            }] += 1;
        }
    }
    println!(
        "ORIGINAL art {} IDs models/home/static {counts:?} missing {missing:?}",
        ids.len()
    );
    assert!(missing.is_empty());
    let mut seen = HashSet::new();
    for mask in (0..32).filter(|m| m & 8 == 0 || m & 7 == 7) {
        let key = format!("@tower_{mask}");
        let reply = cache.render(&root, requested(vec![key.clone()]));
        let pic = &reply["tiles"][0];
        assert_eq!(pic["name"], key);
        assert_eq!(pic["down"], true);
        assert!(pic["size"][1].as_f64().unwrap() > 240.);
        assert!(
            seen.insert(pic["src"].as_str().unwrap().to_string()),
            "reused art for {mask}"
        );
    }
    println!("LIGHTHOUSE {} distinct variants", seen.len());
    seen.clear();
    for mask in 0u8..32 {
        let key = format!("@gate_{mask}");
        let reply = cache.render(&root, requested(vec![key.clone()]));
        let pic = &reply["tiles"][0];
        assert_eq!(pic["name"], key);
        assert_eq!(pic["layers"], 1 + mask.count_ones());
        assert!(seen.insert(pic["src"].as_str().unwrap().to_string()));
    }
    println!("LEVEL GATE {} distinct variants", seen.len());
    let eggs = cache.render(
        &root,
        requested(vec![
            "@egg_1".into(),
            "@egg_2".into(),
            "@egg_3".into(),
            "@egg_0".into(),
        ]),
    );
    assert_eq!(eggs["tiles"].as_array().unwrap().len(), 3);
    assert_eq!(
        eggs["tiles"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["src"].as_str().unwrap())
            .collect::<HashSet<_>>()
            .len(),
        3
    );
    let pair = cache.render(
        &root,
        vec!["@object_shop".into(), "lighthouse_chest".into()],
    );
    assert_eq!(pair["tiles"][1]["cutout"], true);
    assert!((224.0..255.).contains(&pair["tiles"][0]["size"][0].as_f64().unwrap()));
}

#[test]
fn wide_chests_use_the_original_aspect_and_floor() {
    let bytes = png_bytes(4, 2, png::ColorType::Rgba, &[240; 32]);
    let tile = decode(&bytes, Frame::Grounded, &mut budget()).unwrap();
    assert_eq!(tile.len(), 32 * 32 * 4);
    assert!(tile[..32 * 16 * 4].iter().all(|v| *v == 0));
    assert!(tile[32 * 16 * 4..].iter().all(|v| *v == 240));
    assert!(decode(&bytes, Frame::Image, &mut budget())
        .unwrap()
        .iter()
        .all(|v| *v == 240));
}
