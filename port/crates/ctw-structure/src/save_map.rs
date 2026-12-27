//! The map dictionary in a save is sparse and independent of inventory IDs.
//! This decoder reads only the two material layers. It cannot identify a save
//! slot or establish who placed any particular material.
use std::collections::{BTreeMap, BTreeSet};

// Steam 27501645 writes the same version-1 world layout with a new file
// magic. Keep the magic explicit so an unknown build still fails closed.
pub const MAGICS: [u32; 3] = [0x26d, 0x276, 0x277];
pub const VERSION: u32 = 1;
pub const SECONDARY_VERSION: u32 = 2;
const EMPTY: u16 = u16::MAX;
pub(crate) const CELL: usize = 22;
const MAX_NAMES: usize = 8192;
const MAX_AREA: usize = 200_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveMap {
    pub width: usize,
    pub height: usize,
    pub names: BTreeMap<u16, String>,
    pub tiles: Vec<(u16, u16)>,
}

fn word(b: &[u8], start: usize) -> Option<u32> {
    Some(u32::from_le_bytes(
        b.get(start..start + 4)?.try_into().ok()?,
    ))
}

/// The 0x276 and 0x277 main-world files share the newer record layout.
/// Keep this decision in one place so downstream tables do not silently use
/// the older offsets when a new Steam magic is introduced.
pub fn is_recent_magic(bytes: &[u8]) -> bool {
    matches!(word(bytes, 0), Some(0x276 | 0x277))
}

pub(crate) fn name_hash(name: &[u8]) -> u32 {
    name.iter().fold(5381u32, |h, c| {
        h.wrapping_mul(33)
            .wrapping_add(c.to_ascii_lowercase() as u32)
    })
}

fn candidate(b: &[u8], source_bound: bool) -> Option<(SaveMap, usize)> {
    let n = word(b, 0)? as usize;
    if !(1..=MAX_NAMES).contains(&n) || b.len() < 12 + n * 14 + CELL {
        return None;
    }
    let mut names = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut prev = None;
    let mut pos = 4;
    for _ in 0..n {
        let id = u16::try_from(word(b, pos)?).ok()?;
        let size = word(b, pos + 4)? as usize;
        if id == EMPTY || prev.is_some_and(|p| p >= id) || !(2..=128).contains(&size) {
            return None;
        }
        pos += 8;
        let (&end, name) = b.get(pos..pos + size)?.split_last()?;
        pos += size;
        if end != 0
            || !name
                .iter()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
            || name_hash(name) != word(b, pos)?
        {
            return None;
        }
        pos += 4;
        let name = std::str::from_utf8(name).ok()?;
        if !seen.insert(name.to_ascii_lowercase()) {
            return None;
        }
        names.insert(id, name.to_owned());
        prev = Some(id);
    }
    let width = word(b, pos)? as usize;
    let height = word(b, pos + 4)? as usize;
    if !(1..=1000).contains(&width) || !(1..=1000).contains(&height) || width * height > MAX_AREA {
        return None;
    }
    pos += 8;
    let cells = b.get(pos..pos + width * height * CELL)?;
    let mut tiles = Vec::with_capacity(width * height);
    let mut used = vec![false; prev? as usize + 1];
    for raw in cells.chunks_exact(CELL) {
        let front = u16::from_le_bytes([raw[0], raw[1]]);
        let inner = u16::from_le_bytes([raw[2], raw[3]]);
        for id in [front, inner] {
            if id != EMPTY {
                *used.get_mut(id as usize)? = true;
            }
        }
        tiles.push((front, inner));
    }
    // Independent discovery requires exact coverage. For an edit at a
    // previously proved location the exact source dictionary stays in place.
    let mut ids = used
        .iter()
        .enumerate()
        .filter(|(_, yes)| **yes)
        .map(|(i, _)| i as u16);
    if source_bound {
        if !ids.all(|id| names.contains_key(&id)) {
            return None;
        }
    } else if !ids.eq(names.keys().copied()) {
        return None;
    }
    Some((
        SaveMap {
            width,
            height,
            names,
            tiles,
        },
        pos,
    ))
}

/// Environmental data from the very same verified grid. Only the exploration
/// bit and the observed water codes are interpreted. Never normalize the other
/// flag bits or neighboring fields in a saved map.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Environment {
    pub water: Vec<u8>,
    pub explored: Vec<u8>,
}
pub fn water_code(v: u16) -> bool {
    matches!(v, 0 | 128 | 129 | 131 | 135 | 143 | 159)
}
impl Environment {
    pub(crate) fn read_at(bytes: &[u8], start: usize, count: usize) -> Self {
        let rows = bytes[start..start + count * CELL].chunks_exact(CELL);
        let mut water = Vec::with_capacity(count);
        let mut explored = Vec::with_capacity(count);
        for raw in rows {
            water.push(raw[10]);
            explored.push(u8::from(raw[6] & 2 == 0));
        }
        Self { water, explored }
    }
    pub fn known_codes(&self) -> bool {
        self.water.iter().all(|&v| water_code(u16::from(v)))
    }
}

pub fn decode_environment(bytes: &[u8]) -> Result<(SaveMap, Environment), &'static str> {
    let (map, start) = decode_located(bytes)?;
    let environment = Environment::read_at(bytes, start, map.tiles.len());
    Ok((map, environment))
}

/// Secondary world copies must use the observed grid encoding.
/// Reject unfamiliar layer tags, water codes or flags even if both visible
/// layer dictionaries happen to decode.
pub(crate) fn secondary_grid_checked(bytes: &[u8], start: usize, count: usize) -> bool {
    bytes[start..start + count * CELL]
        .chunks_exact(CELL)
        .all(|raw| raw[4..6] == [255, 255] && matches!(raw[6], 0 | 2) && water_code(raw[10].into()))
}

pub(crate) fn dictionary_start(source: &SaveMap, cells: usize) -> Result<usize, &'static str> {
    let size = 12
        + source
            .names
            .values()
            .map(|name| 13 + name.len())
            .sum::<usize>();
    cells
        .checked_sub(size)
        .filter(|start| *start >= 8)
        .ok_or("原地图材质字典不完整")
}

/// Re-read an equal-length derivative against its verified source.
/// This is not a discovery path. It requires the same header, dictionary
/// bytes, sparse IDs, dimensions and cell location. Other tables can differ
/// in a combined project, so their own decoders verify them separately.
pub fn decode_copy_environment(
    original: &[u8],
    copy: &[u8],
) -> Result<(SaveMap, Environment), &'static str> {
    if original.len() != copy.len() || original.get(..8) != copy.get(..8) {
        return Err("副本文件头、长度或来源版本不一致");
    }
    let (source, cells) = decode_located(original)?;
    if word(original, 4) == Some(SECONDARY_VERSION) {
        let count = source.tiles.len();
        let end = cells + count * CELL;
        if !secondary_grid_checked(original, cells, count)
            || !secondary_grid_checked(copy, cells, count)
            || original[..cells] != copy[..cells]
            || original[end..] != copy[end..]
            || original[cells..end]
                .chunks_exact(CELL)
                .zip(copy[cells..end].chunks_exact(CELL))
                .any(|(a, b)| a[4..6] != b[4..6] || a[7..10] != b[7..10] || a[11..] != b[11..])
        {
            return Err("第二世界的地图标签或非编辑字段变化，无法复核副本");
        }
    }
    let start = dictionary_start(&source, cells)?;
    if original[start..cells] != copy[start..cells] {
        return Err("副本改动了原地图的材质字典或尺寸");
    }
    let (map, local) = candidate(&copy[start..], true).ok_or("副本包含未知材质或无效图层")?;
    if start + local != cells
        || source.names != map.names
        || (source.width, source.height) != (map.width, map.height)
    {
        return Err("副本图层与原图位置不一致");
    }
    let env = Environment::read_at(copy, cells, map.tiles.len());
    Ok((map, env))
}

pub fn decode(bytes: &[u8]) -> Result<SaveMap, &'static str> {
    decode_located(bytes).map(|(map, _)| map)
}

/// Narrow fallback for comparing a verified, resized main-world copy.
/// An unused dictionary entry prevents independent discovery. Require every
/// non-grid byte to match the rebuilt copy, not just its length. Return a
/// private comparison buffer with original tiles for the non-grid readers.
/// The observed grid itself is always decoded from the observed bytes.
pub fn compare_resized_grid(
    original: &[u8],
    rebuilt: &[u8],
    observed: &[u8],
) -> Result<((SaveMap, Environment), Vec<u8>), &'static str> {
    const BAD: &str = "整合副本的非地图区段、尺寸或原始字典不一致";
    if rebuilt.len() != observed.len()
        || rebuilt.len() == original.len()
        || original.get(..8) != observed.get(..8)
        || word(original, 4) != Some(VERSION)
    {
        return Err(BAD);
    }
    let (map, start) = decode_located(original)?;
    let end = start + map.tiles.len() * CELL;
    let dict = dictionary_start(&map, start)?;
    if end > observed.len()
        || original[dict..start] != observed[dict..start]
        || rebuilt[..start] != observed[..start]
        || rebuilt[end..] != observed[end..]
    {
        return Err(BAD);
    }
    // Only the two material IDs may differ in this comparison. Preserve
    // water, exploration and every unidentified cell field.
    if rebuilt[start..end]
        .chunks_exact(CELL)
        .zip(observed[start..end].chunks_exact(CELL))
        .any(|(a, b)| a[4..] != b[4..])
    {
        return Err(BAD);
    }
    let mut base = observed.to_vec();
    base[start..end].copy_from_slice(&original[start..end]);
    if decode_located(&base)? != (map, start) {
        return Err(BAD);
    }
    Ok((decode_copy_environment(&base, observed)?, base))
}

// Only offsets returned by a complete, unique parse can describe the grid.
pub(crate) fn decode_located(bytes: &[u8]) -> Result<(SaveMap, usize), &'static str> {
    // Only 0x26d has been observed with the secondary world marker.
    // This grid parser does not authorize any slot or inventory edit.
    if !((matches!(word(bytes, 0), Some(0x26d | 0x276 | 0x277)) && word(bytes, 4) == Some(VERSION))
        || (word(bytes, 0) == Some(0x26d) && word(bytes, 4) == Some(SECONDARY_VERSION)))
    {
        return Err("存档版本未识别");
    }
    let mut found = None;
    // The variable tables preceding the dictionary can be of any length.
    // Check the three little-endian headers before trying variable records.
    let mut start = 8;
    while start + 48 <= bytes.len() {
        // Length is at most 128, usually followed by three zero bytes.
        // Reject the common zero and 0xff tile runs before constructing slices.
        if bytes[start + 8] == 0 || bytes[start + 8] > 128 {
            start += 1;
            continue;
        }
        let b = &bytes[start..];
        if b[11] == 0
            && b[10] == 0
            && b[9] == 0
            && (2..=128).contains(&b[8])
            && b[7] == 0
            && b[6] == 0
            && b[3] == 0
            && b[2] == 0
            && b[12].is_ascii_alphanumeric()
        {
            if let Some((map, cells_at)) = candidate(b, false) {
                if found.replace((map, start + cells_at)).is_some() {
                    return Err("存档包含多个有效地图表");
                }
            }
        }
        start += 1;
    }
    found.ok_or("未找到完整的地图方块字典和图层")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(magic: u32, names: &[(u32, &str)], layers: &[(u16, u16)]) -> Vec<u8> {
        let mut b = magic.to_le_bytes().to_vec();
        b.extend(VERSION.to_le_bytes());
        b.extend([7, 6, 3]);
        b.extend((names.len() as u32).to_le_bytes());
        for &(id, name) in names {
            b.extend(id.to_le_bytes());
            b.extend((name.len() as u32 + 1).to_le_bytes());
            b.extend(name.as_bytes());
            b.push(0);
            b.extend(name_hash(name.as_bytes()).to_le_bytes());
        }
        b.extend((layers.len() as u32).to_le_bytes());
        b.extend(1u32.to_le_bytes());
        for &(a, b2) in layers {
            b.extend(a.to_le_bytes());
            b.extend(b2.to_le_bytes());
            b.extend([0; 18]);
        }
        b
    }

    #[test]
    fn both_headers_sparse_ids_case_insensitive_hash_and_arbitrary_prefix() {
        assert_eq!(name_hash(b"dirt"), 0x7c95b338);
        assert_eq!(name_hash(b"chain_mine_L"), name_hash(b"chain_mine_l"));
        for magic in MAGICS {
            let layers = [(4, EMPTY), (EMPTY, 3683), (4, 3683)];
            let mut bytes = sample(magic, &[(4, "dirt_coal"), (3683, "chain_mine_L")], &layers);
            bytes.extend([9; 36]);
            let map = decode(&bytes).unwrap();
            assert_eq!((map.width, map.height), (3, 1));
            assert_eq!(map.names[&3683], "chain_mine_L");
            assert_eq!(map.tiles, layers);
        }
    }

    #[test]
    fn rejects_incomplete_mixed_and_ambiguous_maps() {
        let raw = sample(MAGICS[0], &[(4, "dirt")], &[(4, EMPTY)]);
        assert!(decode(&raw).is_ok());
        let mut second = raw.clone();
        second[4] = 2;
        assert!(decode(&second).is_ok());
        second[0] = 0x76;
        assert!(decode(&second).is_err());
        for i in 0..raw.len() {
            assert!(decode(&raw[..i]).is_err());
        }
        // magic, version, count, id, length, terminator, hash and both dimensions
        for i in [0, 4, 11, 15, 19, 27, 28, 32, 36] {
            let mut bad = raw.clone();
            bad[i] ^= 1;
            assert!(decode(&bad).is_err(), "byte {i}");
        }
        let mut huge = raw.clone();
        huge[32..36].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&huge).is_err());
        let mut duplicated = raw.clone();
        duplicated.extend_from_slice(&raw[8..]);
        assert!(decode(&duplicated).is_err());
    }

    #[test]
    fn accepts_the_current_steam_27501645_magic() {
        let bytes = sample(0x277, &[(4, "dirt")], &[(4, EMPTY)]);
        assert!(decode(&bytes).is_ok());
    }

    #[test]
    fn source_bound_reader_only_accepts_the_original_dictionary_and_known_ids() {
        let original = sample(MAGICS[0], &[(4, "dirt"), (7, "wall")], &[(4, 7)]);
        let (_, cell) = decode_located(&original).unwrap();
        let mut copy = original.clone();
        copy[cell..cell + 4].fill(255);
        assert!(decode_environment(&copy).is_err());
        assert_eq!(
            decode_copy_environment(&original, &copy).unwrap().0.tiles,
            [(EMPTY, EMPTY)]
        );
        assert!(decode_copy_environment(&copy, &original).is_err());
        for i in [0, 4, cell - 9, cell - 4] {
            let mut bad = copy.clone();
            bad[i] ^= 1;
            assert!(decode_copy_environment(&original, &bad).is_err());
        }
        for id in [0u16, 5, 8, 65534] {
            let mut bad = copy.clone();
            bad[cell..cell + 2].copy_from_slice(&id.to_le_bytes());
            assert!(decode_copy_environment(&original, &bad).is_err());
        }
        copy.pop();
        assert!(decode_copy_environment(&original, &copy).is_err());
    }

    #[test]
    fn resized_project_needs_verified_non_grid_bytes_and_unknown_ids_stay_invalid() {
        let mut original = sample(
            MAGICS[1],
            &[(4, "dirt"), (7, "wall")],
            &[(4, 7), (4, EMPTY)],
        );
        original.extend([3; 128]);
        let (_, cell) = decode_located(&original).unwrap();
        let mut rebuilt = original[..original.len() - 32].to_vec();
        rebuilt[cell..cell + 4].fill(255);
        let mut next = rebuilt.clone();
        next[cell + CELL..cell + CELL + 2].fill(255);
        assert!(decode_environment(&next).is_err());
        assert!(decode_copy_environment(&original, &next).is_err());
        let ((grid, _), base) = compare_resized_grid(&original, &rebuilt, &next).unwrap();
        assert_eq!(grid.tiles, [(EMPTY, EMPTY); 2]);
        assert_eq!(base, original[..base.len()]);
        for i in [
            0,
            4,
            8,
            cell - 1,
            cell + 4,
            cell + 6,
            cell + 10,
            cell + 21,
            cell + 2 * CELL,
            next.len() - 1,
        ] {
            let mut bad = next.clone();
            bad[i] ^= 1;
            assert!(
                compare_resized_grid(&original, &rebuilt, &bad).is_err(),
                "byte {i}"
            );
        }
        assert!(compare_resized_grid(&original, &rebuilt, &next[..next.len() - 1]).is_err());
        for length in [0, 8, cell + 1, cell + 2 * CELL - 1] {
            assert!(compare_resized_grid(&original, &rebuilt[..length], &next[..length]).is_err());
        }
        next[cell..cell + 2].copy_from_slice(&5u16.to_le_bytes());
        assert!(compare_resized_grid(&original, &rebuilt, &next).is_err());
    }

    #[test]
    fn rejects_duplicate_unsorted_unused_and_undefined_entries() {
        for names in [
            [(4, "dirt"), (4, "wall")],
            [(4, "dirt"), (2, "wall")],
            [(4, "dirt"), (5, "Dirt")],
            [(4, "dirt"), (5, "bad/name")],
            [(4, "dirt"), (65535, "wall")],
            [(4, "dirt"), (70000, "wall")],
        ] {
            let layers = [(4, names[1].0 as u16)];
            assert!(decode(&sample(MAGICS[1], &names, &layers)).is_err());
        }
        for layers in [[(4, 5)], [(4, EMPTY)], [(9, 7)], [(EMPTY, EMPTY)]] {
            assert!(decode(&sample(MAGICS[1], &[(4, "dirt"), (7, "wall")], &layers)).is_err());
        }
    }
}
