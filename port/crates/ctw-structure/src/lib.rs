//! Port of `structure_geometry.py`.
//!
//! This is the pilot module for the Rust rewrite: 201 lines of pure logic, no
//! game process, no I/O. The point is not that it is hard — it is that the
//! *semantics* have to match Python exactly, and several of them are not
//! obvious:
//!
//!   * `record.get(k, record["j"])` evaluates the default eagerly, so a missing
//!     `j` raises even when `k` is present. Reproduced with `required()`.
//!   * `int()` truncates toward zero; `float()` of an int gives `x.0`, and the
//!     JSON text of that is `"112.0"` — which feeds a SHA-256. `py_float_repr`
//!     exists for that single reason.
//!   * `sorted(rows)` compares int and float numerically, so the sort key is a
//!     tuple of typed values, not a JSON string.
//!   * `display_regions` groups into a `dict` and iterates `.values()`, i.e. in
//!     first-insertion order. `HashMap` would not preserve that, so grouping
//!     uses an ordered `Vec`.
//!
//! Everything that could diverge is exercised by `port/cases/cases.jsonl`.

pub mod grid_edit;
pub mod layer_review;
pub mod object_plan;
pub mod portal_room;
pub mod quest_log;
pub mod room_review;
pub mod save_map;
pub mod save_objects;
pub mod template;
pub mod template_objects;
pub mod world_fields;

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub type Cells = BTreeSet<(i64, i64)>;

pub const EXACT_MASK_SOURCES: [&str; 2] = ["placement-readback", "observed-generation"];

/// Python `_structure_map_key` for an absolute Windows save path.
pub fn structure_save_key(
    width: i32,
    height: i32,
    world_width: f32,
    world_height: f32,
    save_path: &str,
) -> Option<String> {
    use blake2::{
        digest::{Update, VariableOutput},
        Blake2sVar,
    };
    if width <= 0 || height <= 0 || !world_width.is_finite() || !world_height.is_finite() {
        return None;
    }
    let path = save_path.replace('/', "\\").to_lowercase();
    let bytes = path.as_bytes();
    if bytes.len() < 4
        || !bytes[0].is_ascii_alphabetic()
        || bytes[1] != b':'
        || bytes[2] != b'\\'
        || !path.ends_with("\\game1.sav")
    {
        return None;
    }
    let parent = path.strip_suffix("\\game1.sav")?;
    let (prefix, slot) = parent.rsplit_once("\\saves\\")?;
    let digits = slot.strip_prefix("slot")?;
    if prefix.len() < 2
        || digits.is_empty()
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || path.split('\\').any(|part| part == "." || part == "..")
    {
        return None;
    }
    let path_hash = Sha256::digest(path.as_bytes());
    let save_identity = format!("save-path-{}", hex(&path_hash)[..32].to_string());
    let base = format!("{width}x{height}:{world_width:.1}x{world_height:.1}");
    let mut first = Blake2sVar::new(12).ok()?;
    Update::update(&mut first, base.as_bytes());
    let mut result = [0u8; 12];
    first.finalize_variable(&mut result).ok()?;
    let map_identity = format!("world-{}", hex(&result));
    let mut second = Blake2sVar::new(12).ok()?;
    Update::update(&mut second, map_identity.as_bytes());
    Update::update(&mut second, save_identity.as_bytes());
    second.finalize_variable(&mut result).ok()?;
    Some(format!("world-{}", hex(&result)))
}

#[derive(Debug)]
pub struct PyError(pub String);

impl std::fmt::Display for PyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for PyError {}

type Result<T> = std::result::Result<T, PyError>;

fn err<T>(what: &str) -> Result<T> {
    Err(PyError(what.to_string()))
}

// ───────────────────────── Python-compatible scalars ─────────────────────────

/// `int(value)` — truncates toward zero, accepts numeric strings and bools.
pub fn py_int(value: &Value) -> Result<i64> {
    match value {
        Value::Bool(b) => Ok(i64::from(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Ok(i)
            } else if let Some(u) = n.as_u64() {
                Ok(u.min(i64::MAX as u64) as i64)
            } else if let Some(f) = n.as_f64() {
                Ok(f.trunc() as i64)
            } else {
                err("int(): unsupported number")
            }
        }
        Value::String(s) => {
            let t = s.trim();
            if let Ok(i) = t.parse::<i64>() {
                Ok(i)
            } else if let Ok(f) = t.parse::<f64>() {
                Ok(f.trunc() as i64)
            } else {
                err("int(): invalid literal")
            }
        }
        _ => err("int(): unsupported type"),
    }
}

/// `float(value)`.
pub fn py_float(value: &Value) -> Result<f64> {
    match value {
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        Value::Number(n) => n
            .as_f64()
            .ok_or_else(|| PyError("float(): unsupported number".into())),
        Value::String(s) => s
            .trim()
            .parse::<f64>()
            .map_err(|_| PyError("float(): invalid literal".into())),
        _ => err("float(): unsupported type"),
    }
}

/// `repr(float)` as JSON would render it: integral values keep the `.0`.
pub fn py_float_repr(v: f64) -> String {
    if v.is_nan() {
        return "NaN".to_string();
    }
    if v.is_infinite() {
        return if v > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if v == v.trunc() && v.abs() < 1e16 {
        return format!("{:.1}", v);
    }
    // Known limitation: for |v| outside ~1e-5..1e16 Python switches to
    // exponent form ("1e+300"), ryu does not ("1e300"). Coordinates in this
    // project never reach that range.
    format!("{}", v)
}

/// `str(value)` for the types that reach `str()` in the original code.
pub fn py_str(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "True".to_string(),
        Value::Bool(false) => "False".to_string(),
        Value::Null => "None".to_string(),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                i.to_string()
            } else if let Some(u) = n.as_u64() {
                u.to_string()
            } else if let Some(f) = n.as_f64() {
                py_float_repr(f)
            } else {
                n.to_string()
            }
        }
        other => other.to_string(),
    }
}

fn as_object<'a>(value: &'a Value, what: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| PyError(format!("{}: not a mapping", what)))
}

/// `obj[key]` — raises when absent, like Python.
fn required<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a Value> {
    obj.get(key)
        .ok_or_else(|| PyError(format!("KeyError: '{}'", key)))
}

/// `obj.get(key, default)` — `default` is evaluated eagerly by the caller,
/// which is why `required` is used for the fallback expression.
fn or_default<'a>(obj: &'a Map<String, Value>, key: &str, default: &'a Value) -> &'a Value {
    obj.get(key).unwrap_or(default)
}

// ───────────────────────── mask decoding ─────────────────────────

/// `mask_cells` — decode a complete mask without padding or rectangle fallback.
pub fn mask_cells(record: &Value) -> Cells {
    match mask_cells_inner(record) {
        Ok(cells) => cells,
        Err(_) => Cells::new(),
    }
}

fn mask_cells_inner(record: &Value) -> Result<Cells> {
    let obj = as_object(record, "record")?;
    let col_default = required(obj, "col")?;
    let row_default = required(obj, "row")?;
    let width_default = required(obj, "width")?;
    let height_default = required(obj, "height")?;

    let col = py_int(or_default(obj, "mask_origin_col", col_default))?;
    let row = py_int(or_default(obj, "mask_origin_row", row_default))?;
    let width = py_int(or_default(obj, "mask_width", width_default))?;
    let height = py_int(or_default(obj, "mask_height", height_default))?;

    if col < 0 || row < 0 || !(1..=400).contains(&width) || !(1..=400).contains(&height) {
        return Ok(Cells::new());
    }
    let mask = match obj.get("mask") {
        Some(Value::Array(items)) => items,
        _ => return Ok(Cells::new()),
    };
    if mask.len() as i64 != height {
        return Ok(Cells::new());
    }

    let mut cells = Cells::new();
    for (r, line) in mask.iter().enumerate() {
        let text = match line {
            Value::String(s) => s,
            _ => return Ok(Cells::new()),
        };
        if text.chars().count() as i64 != width {
            return Ok(Cells::new());
        }
        if text.chars().any(|c| c != '0' && c != '1') {
            return Ok(Cells::new());
        }
        for (c, flag) in text.chars().enumerate() {
            if flag == '1' {
                cells.insert((col + c as i64, row + r as i64));
            }
        }
    }
    Ok(cells)
}

/// `exact_mask` — only a proven mask counts as exact.
pub fn exact_mask(record: &Value) -> bool {
    let Some(obj) = record.as_object() else {
        return false;
    };
    let source_ok = obj
        .get("mask_source")
        .and_then(Value::as_str)
        .map(|s| EXACT_MASK_SOURCES.contains(&s))
        .unwrap_or(false);
    let confidence_ok = obj
        .get("mask_confidence")
        .and_then(Value::as_str)
        .map(|s| s == "exact")
        .unwrap_or(false);
    source_ok && confidence_ok && !mask_cells(record).is_empty()
}

// ───────────────────────── bounds / encoding ─────────────────────────

pub fn cells_bounds(cells: &Cells) -> Option<(i64, i64, i64, i64)> {
    let mut iter = cells.iter();
    let (first_c, first_r) = *iter.next()?;
    let (mut left, mut top, mut right, mut bottom) = (first_c, first_r, first_c, first_r);
    for (c, r) in iter {
        left = left.min(*c);
        top = top.min(*r);
        right = right.max(*c);
        bottom = bottom.max(*r);
    }
    Some((left, top, right - left + 1, bottom - top + 1))
}

pub fn cells_bounds_value(cells: &Cells) -> Option<Value> {
    cells_bounds(cells).map(|(col, row, width, height)| {
        json!({"col": col, "row": row, "width": width, "height": height})
    })
}

/// `encode_mask` — rebuild a compact mask from a cell set.
pub fn encode_mask(cells: &Cells) -> Value {
    let Some((c0, r0, width, height)) = cells_bounds(cells) else {
        return json!({});
    };
    if width > 400 || height > 400 {
        return json!({});
    }
    let mut rows = Vec::with_capacity(height as usize);
    for r in 0..height {
        let mut line = String::with_capacity(width as usize);
        for c in 0..width {
            line.push(if cells.contains(&(c0 + c, r0 + r)) {
                '1'
            } else {
                '0'
            });
        }
        rows.push(Value::String(line));
    }
    json!({
        "mask": rows,
        "mask_origin_col": c0,
        "mask_origin_row": r0,
        "mask_width": width,
        "mask_height": height,
        "occupied_cells": cells.len(),
        "occupied_bounds": {"col": c0, "row": r0, "width": width, "height": height},
    })
}

/// A read-only material-neighbourhood estimate. The returned mask is never
/// exact ownership evidence and must not be used for destructive operations.
pub fn estimate_native_occupancy(
    tiles: &[(u16, u16)],
    map_width: usize,
    map_height: usize,
    col: usize,
    row: usize,
    width: usize,
    height: usize,
) -> Result<Value> {
    use std::collections::{HashMap, HashSet};
    let expected = map_width
        .checked_mul(map_height)
        .ok_or_else(|| PyError("map dimensions overflow".into()))?;
    if tiles.len() != expected
        || width == 0
        || height == 0
        || col.checked_add(width).is_none_or(|end| end > map_width)
        || row.checked_add(height).is_none_or(|end| end > map_height)
    {
        return err("invalid map or candidate bounds");
    }
    let c0 = col.saturating_sub(1);
    let r0 = row.saturating_sub(1);
    let c1 = (col + width).min(map_width - 1);
    let r1 = (row + height).min(map_height - 1);
    let mut inside = HashMap::new();
    let mut ring = HashMap::new();
    let mut live = Vec::new();
    for r in r0..=r1 {
        for c in c0..=c1 {
            let pair = tiles[r * map_width + c];
            if pair == (u16::MAX, u16::MAX) {
                continue;
            }
            if (col..col + width).contains(&c) && (row..row + height).contains(&r) {
                *inside.entry(pair).or_insert(0usize) += 1;
                live.push(json!([c, r]));
            } else {
                *ring.entry(pair).or_insert(0usize) += 1;
            }
        }
    }
    const KNOWN: [u16; 8] = [326, 328, 329, 334, 2408, 1947, 1964, 1444];
    let distinctive: HashSet<(u16, u16)> = inside
        .into_iter()
        .filter_map(|(pair, count)| {
            (count >= 2
                && pair.0 != 1388
                && pair.1 != 1388
                && (!ring.contains_key(&pair)
                    || KNOWN.contains(&pair.0)
                    || KNOWN.contains(&pair.1)))
            .then_some(pair)
        })
        .collect();
    let mut occupied = Cells::new();
    for r in row..row + height {
        for c in col..col + width {
            if distinctive.contains(&tiles[r * map_width + c]) {
                occupied.insert((c as i64, r as i64));
            }
        }
    }
    for r in r0..=r1 {
        for c in c0..=c1 {
            let point = (c as i64, r as i64);
            if !occupied.contains(&point)
                && distinctive.contains(&tiles[r * map_width + c])
                && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dc, dr)| occupied.contains(&(point.0 + dc, point.1 + dr)))
            {
                occupied.insert(point);
            }
        }
    }
    let mut result = Map::new();
    result.insert("scan_cell_count".into(), json!(live.len()));
    result.insert("_live_cells".into(), json!(live));
    if !occupied.is_empty() {
        if let Value::Object(mask) = encode_mask(&occupied) {
            result.extend(mask);
            result.insert("mask_source".into(), json!("native-material-neighborhood"));
            result.insert("mask_confidence".into(), json!("conservative"));
        }
    }
    Ok(Value::Object(result))
}

#[cfg(test)]
mod occupancy_tests {
    use super::{
        estimate_native_occupancy, exact_mask, mask_cells, region_signature, registry_signature,
        validate_observation,
    };
    use std::path::PathBuf;

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn captured_portal_reentry_stays_estimated_and_inside_observed_mask() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/research/portal-clean-room-20261026/reentry-20261026");
        let bytes = std::fs::read(root.join("map_tiles.bin")).expect("captured map");
        assert_eq!(bytes.len(), 230 * 100 * 32);
        let tiles: Vec<_> = bytes
            .chunks_exact(32)
            .map(|cell| {
                (
                    u16::from_le_bytes([cell[0], cell[1]]),
                    u16::from_le_bytes([cell[2], cell[3]]),
                )
            })
            .collect();
        let mut estimate = estimate_native_occupancy(&tiles, 230, 100, 107, 66, 18, 14).unwrap();
        let sample: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join("reentry_spawn_mask.json")).unwrap())
                .unwrap();
        let exact = serde_json::json!({
            "col": 107, "row": 66, "width": 18, "height": 14,
            "mask": sample["mask"], "mask_source": "observed-generation",
            "mask_confidence": "exact"
        });
        let object = estimate.as_object_mut().unwrap();
        object.insert("col".into(), 107.into());
        object.insert("row".into(), 66.into());
        object.insert("width".into(), 18.into());
        object.insert("height".into(), 14.into());
        let found = mask_cells(&estimate);
        let reference = mask_cells(&exact);
        assert_eq!(reference.len(), 172);
        assert_eq!(found.len(), 163);
        assert!(found.is_subset(&reference));
        assert!(!exact_mask(&estimate));
    }

    #[test]
    #[cfg_attr(not(feature = "historical-fixtures"), ignore = "Requires private historical map samples")]
    fn captured_observation_requires_unchanged_registry_layers_and_unique_objects() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../docs/research/portal-clean-room-20261026/reentry-20261026");
        let bytes = std::fs::read(root.join("map_tiles.bin")).unwrap();
        let sample: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join("reentry_spawn_mask.json")).unwrap())
                .unwrap();
        let mut front = Vec::new();
        let mut inner = Vec::new();
        for row in 66..80 {
            for col in 107..125 {
                let offset = (row * 230 + col) * 32;
                front.push(u16::from_le_bytes([bytes[offset], bytes[offset + 1]]));
                inner.push(u16::from_le_bytes([bytes[offset + 2], bytes[offset + 3]]));
            }
        }
        let region = serde_json::json!({"cols": 18, "rows": 14, "front": front, "w2": inner});
        let room_bytes = std::fs::read(root.join("underroom_records.bin")).unwrap();
        let records: Vec<_> = room_bytes.chunks_exact(0x34).enumerate().map(|(index, raw)| {
            let number = |offset| f32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap());
            serde_json::json!({"record_index": index,
                "width": number(12).round_ties_even() as i32, "height": number(16).round_ties_even() as i32,
                "native_anchor_col": number(4).round_ties_even() as i32,
                "native_anchor_row": number(8).round_ties_even() as i32,
                "native_type": u32::from_le_bytes(raw[..4].try_into().unwrap())})
        }).collect();
        assert_eq!(records.len(), 9);
        assert_eq!(
            registry_signature(&records).unwrap(),
            "13926781c302cd194725faa060cc8c1441adbf72d2c700d8a931c38cb56d5ade"
        );
        let objects = vec![
            serde_json::json!({"id": "portal", "col": 119, "row": 74}),
            serde_json::json!({"id": "prison_door", "col": 111, "row": 74}),
        ];
        let observation = serde_json::json!({
            "col": 107, "row": 66, "width": 18, "height": 14,
            "mask_origin_col": 107, "mask_origin_row": 66, "mask_width": 18, "mask_height": 14,
            "mask": sample["mask"], "mask_source": "observed-generation", "mask_confidence": "exact",
            "native_record_index": 8, "registry_signature": registry_signature(&records).unwrap(),
            "layer_signature": region_signature(&region).unwrap(),
            "required_objects": objects
        });
        assert!(validate_observation(&observation, &records, &objects, &region, 230, 100).unwrap());
        let mut outside = observation.clone();
        outside["required_objects"][0]["col"] = serde_json::json!(106);
        let mut outside_objects = objects.clone();
        outside_objects[0]["col"] = serde_json::json!(106);
        assert!(
            !validate_observation(&outside, &records, &outside_objects, &region, 230, 100).unwrap()
        );
        let mut repeated_required = observation.clone();
        repeated_required["required_objects"] = serde_json::json!([objects[0], objects[0]]);
        assert!(
            !validate_observation(&repeated_required, &records, &objects, &region, 230, 100)
                .unwrap()
        );
        let mut changed = region.clone();
        changed["front"][0] = serde_json::json!(123);
        assert!(
            !validate_observation(&observation, &records, &objects, &changed, 230, 100).unwrap()
        );
        assert!(
            !validate_observation(&observation, &records, &objects[..1], &region, 230, 100)
                .unwrap()
        );
        let mut duplicates = objects.clone();
        duplicates.push(objects[0].clone());
        assert!(
            !validate_observation(&observation, &records, &duplicates, &region, 230, 100).unwrap()
        );
        let mut extra = records.clone();
        extra.push(serde_json::json!({"record_index": 9, "width": 1, "height": 1}));
        assert!(!validate_observation(&observation, &extra, &objects, &region, 230, 100).unwrap());
        assert!(
            !validate_observation(&observation, &records, &objects, &region, 120, 100).unwrap()
        );
    }

    #[test]
    fn structure_save_key_matches_python_and_rejects_ambiguous_paths() {
        let path = r"C:\Users\Test\AppData\Roaming\dekovir\CraftTheWorld\saves\slot1\game1.sav";
        assert_eq!(
            super::structure_save_key(230, 100, 13800.0, 6000.0, path).as_deref(),
            Some("world-0295bc2612dbd4861d0541be")
        );
        assert!(
            super::structure_save_key(230, 100, 13800.0, 6000.0, r"saves\slot1\game1.sav")
                .is_none()
        );
        assert!(super::structure_save_key(
            230,
            100,
            13800.0,
            6000.0,
            r"C:\game\saves\slot1\..\game1.sav"
        )
        .is_none());
        assert!(super::structure_save_key(230, 100, f32::NAN, 6000.0, path).is_none());
    }
}

/// `span_bounds` — candidate inclusive endpoints for the integer midpoint path.
pub fn span_bounds(
    col: f64,
    row: f64,
    width: f64,
    height: f64,
    map_width: i64,
    map_height: i64,
) -> Option<(i64, i64, i64, i64)> {
    if ![col, row, width, height].iter().all(|v| v.is_finite()) {
        return None;
    }
    if width < 0.0 || height < 0.0 || width > 400.0 || height > 400.0 {
        return None;
    }
    // `math.ceil(x - w/2 - 1e-5)` — the epsilon is load-bearing: without it an
    // exact half-cell centre would round up and shift the whole window.
    let left = (col - width / 2.0 - 1e-5).ceil() as i64;
    let top = (row - height / 2.0 - 1e-5).ceil() as i64;
    let right = (col + width / 2.0 - 1e-5).ceil() as i64;
    let bottom = (row + height / 2.0 - 1e-5).ceil() as i64;

    let left = left.max(0);
    let top = top.max(0);
    let right = right.min(map_width - 1);
    let bottom = bottom.min(map_height - 1);

    if right < left || bottom < top {
        return None;
    }
    Some((left, top, right - left + 1, bottom - top + 1))
}

// ───────────────────────── signatures ─────────────────────────

/// `registry_signature` — hash of the native slot table.
pub fn registry_signature(records: &[Value]) -> Result<String> {
    let minus_one = Value::from(-1);
    let zero = Value::from(0.0);

    let mut rows: Vec<(i64, f64, f64, i64, i64, i64)> = Vec::with_capacity(records.len());
    for record in records {
        let obj = as_object(record, "record")?;
        let index_src = or_default(
            obj,
            "record_index",
            or_default(obj, "native_record_index", &minus_one),
        );
        // `r["width"]` is the eager default of `.get("native_span_width", ...)`,
        // so a missing `width` raises even when `native_span_width` exists.
        let width_default = required(obj, "width")?;
        let height_default = required(obj, "height")?;
        rows.push((
            py_int(index_src)?,
            py_float(or_default(obj, "native_anchor_col", &zero))?,
            py_float(or_default(obj, "native_anchor_row", &zero))?,
            py_int(or_default(obj, "native_span_width", width_default))?,
            py_int(or_default(obj, "native_span_height", height_default))?,
            py_int(or_default(obj, "native_type", &minus_one))?,
        ));
    }

    rows.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then(a.1.total_cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
            .then(a.3.cmp(&b.3))
            .then(a.4.cmp(&b.4))
            .then(a.5.cmp(&b.5))
    });

    let mut text = String::from("[");
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            text.push(',');
        }
        text.push_str(&format!(
            "[{},{},{},{},{},{}]",
            row.0,
            py_float_repr(row.1),
            py_float_repr(row.2),
            row.3,
            row.4,
            row.5
        ));
    }
    text.push(']');

    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    Ok(hex(&hasher.finalize()))
}

/// `region_signature` — hash of a structure region's two layers.
pub fn region_signature(region: &Value) -> Result<String> {
    let obj = as_object(region, "region")?;
    let cols = py_int(required(obj, "cols")?)?;
    let rows = py_int(required(obj, "rows")?)?;
    let count = cols
        .checked_mul(rows)
        .ok_or_else(|| PyError("region size overflow".into()))?;

    let fronts = required(obj, "front")?
        .as_array()
        .ok_or_else(|| PyError("front: not a list".into()))?;
    let inner = required(obj, "w2")?
        .as_array()
        .ok_or_else(|| PyError("w2: not a list".into()))?;

    if count < 1 || count > 160_000 || fronts.len() as i64 != count || inner.len() as i64 != count {
        return err("ValueError: Incomplete structure region");
    }

    let mut hasher = Sha256::new();
    for (a, b) in fronts.iter().zip(inner.iter()) {
        let left = (py_int(a)? & 0xFFFF) as u16;
        let right = (py_int(b)? & 0xFFFF) as u16;
        hasher.update(left.to_le_bytes());
        hasher.update(right.to_le_bytes());
    }
    Ok(hex(&hasher.finalize()))
}

/// Revalidate saved generation evidence against the current registry, objects
/// and complete two-layer region. Map/save identity must be checked by caller.
pub fn validate_observation(
    observation: &Value,
    records: &[Value],
    objects: &[Value],
    region: &Value,
    map_width: i64,
    map_height: i64,
) -> Result<bool> {
    let item = as_object(observation, "observation")?;
    if !exact_mask(observation) {
        return Ok(false);
    }
    let col = py_int(required(item, "mask_origin_col")?)?;
    let row = py_int(required(item, "mask_origin_row")?)?;
    let width = py_int(required(item, "mask_width")?)?;
    let height = py_int(required(item, "mask_height")?)?;
    if col.checked_add(width).is_none_or(|right| right > map_width)
        || row
            .checked_add(height)
            .is_none_or(|bottom| bottom > map_height)
        || col < 0
        || row < 0
        || width <= 0
        || height <= 0
    {
        return Ok(false);
    }
    if item.get("registry_signature").and_then(Value::as_str)
        != Some(registry_signature(records)?.as_str())
    {
        return Ok(false);
    }
    let slot = py_int(required(item, "native_record_index")?)?;
    if records
        .iter()
        .filter(|record| {
            record
                .get("record_index")
                .and_then(|value| py_int(value).ok())
                == Some(slot)
        })
        .count()
        != 1
    {
        return Ok(false);
    }
    if let Some(required_objects) = item.get("required_objects") {
        let expected = required_objects
            .as_array()
            .ok_or_else(|| PyError("required_objects is not a list".into()))?;
        let mut seen = BTreeSet::new();
        for target in expected {
            let target = as_object(target, "required object")?;
            let id = required(target, "id")?
                .as_str()
                .ok_or_else(|| PyError("object id is invalid".into()))?;
            let target_col = py_int(required(target, "col")?)?;
            let target_row = py_int(required(target, "row")?)?;
            if id.is_empty()
                || target_col < col
                || target_col >= col + width
                || target_row < row
                || target_row >= row + height
                || !seen.insert((id.to_owned(), target_col, target_row))
            {
                return Ok(false);
            }
            let matches = objects
                .iter()
                .filter(|object| {
                    object.get("id").and_then(Value::as_str) == Some(id)
                        && object.get("col").and_then(|value| py_int(value).ok())
                            == Some(target_col)
                        && object.get("row").and_then(|value| py_int(value).ok())
                            == Some(target_row)
                })
                .count();
            if matches != 1 {
                return Ok(false);
            }
        }
    }
    if region.get("cols").and_then(Value::as_i64) != Some(width)
        || region.get("rows").and_then(Value::as_i64) != Some(height)
    {
        return Ok(false);
    }
    Ok(item.get("layer_signature").and_then(Value::as_str)
        == Some(region_signature(region)?.as_str()))
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{:02x}", byte));
    }
    out
}

// ───────────────────────── geometry helpers ─────────────────────────

fn point_of(obj: &Map<String, Value>) -> Result<(f64, f64)> {
    let col = py_float(required(obj, "col")?)?;
    let row = py_float(required(obj, "row")?)?;
    Ok((col.floor(), row.floor()))
}

fn inside(bounds: &Map<String, Value>, point: (f64, f64)) -> Result<bool> {
    let col = py_float(required(bounds, "col")?)?;
    let row = py_float(required(bounds, "row")?)?;
    let width = py_float(required(bounds, "width")?)?;
    let height = py_float(required(bounds, "height")?)?;
    Ok(col <= point.0 && point.0 < col + width && row <= point.1 && point.1 < row + height)
}

/// `_member(record)` — note `width`/`height` are passed through uncast.
fn member(record: &Value) -> Result<Value> {
    let obj = as_object(record, "record")?;
    let minus_one = Value::from(-1);
    let index = py_int(or_default(
        obj,
        "record_index",
        or_default(obj, "native_record_index", &minus_one),
    ))?;
    let opened = obj.get("opened").map(|v| v.is_truthy()).unwrap_or(false);
    let width = or_default(obj, "native_span_width", required(obj, "width")?).clone();
    let height = or_default(obj, "native_span_height", required(obj, "height")?).clone();
    Ok(json!({"index": index, "opened": opened, "width": width, "height": height}))
}

trait Truthy {
    fn is_truthy(&self) -> bool;
}

impl Truthy for Value {
    /// Python truthiness for the values that reach `bool()` in the original.
    fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
            Value::String(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
        }
    }
}

// ───────────────────────── decorate ─────────────────────────

/// `decorate` — attach occupancy, focus point and linked objects to a record.
pub fn decorate(record: &Value, objects: &[Value]) -> Result<Value> {
    let mut item = as_object(record, "record")?.clone();
    let cells = mask_cells(record);

    let live: Cells = match item.get("_live_cells") {
        Some(Value::Array(points)) => {
            let mut set = Cells::new();
            for point in points {
                if let Value::Array(pair) = point {
                    if pair.len() >= 2 {
                        set.insert((py_int(&pair[0])?, py_int(&pair[1])?));
                    }
                }
            }
            set
        }
        _ => Cells::new(),
    };

    let bounds: Map<String, Value> = match item.get("candidate_bounds") {
        Some(value) if value.is_truthy() => as_object(value, "candidate_bounds")?.clone(),
        _ => {
            let mut fallback = Map::new();
            for key in ["col", "row", "width", "height"] {
                fallback.insert(key.to_string(), required(&item, key)?.clone());
            }
            fallback
        }
    };

    let mut linked: Vec<Map<String, Value>> = Vec::new();
    for object in objects {
        let obj = as_object(object, "object")?;
        let point = point_of(obj)?;
        if inside(&bounds, point)? {
            linked.push(obj.clone());
        }
    }

    let linked_objects: Vec<Value> = linked
        .iter()
        .map(|obj| {
            let mut slim = Map::new();
            for key in ["id", "name", "col", "row"] {
                if let Some(value) = obj.get(key) {
                    slim.insert(key.to_string(), value.clone());
                }
            }
            Value::Object(slim)
        })
        .collect();

    let exact = exact_mask(&Value::Object(item.clone()));
    let occupancy = if exact {
        "exact"
    } else if !cells.is_empty() {
        "estimated"
    } else if !linked.is_empty() {
        "object-only"
    } else {
        "range-only"
    };

    // `linked.sort(key=lambda o: (str(o.get("id","")) != "portal", str(o.get("id",""))))`
    // — portal first, then by id. A stable sort keeps the original order on ties.
    linked.sort_by(|a, b| {
        let ka = (id_of(a) != "portal", id_of(a));
        let kb = (id_of(b) != "portal", id_of(b));
        ka.cmp(&kb)
    });

    let valid: Cells = if exact { cells.clone() } else { live.clone() };

    let mut focus: Option<(i64, i64)> = None;
    for obj in &linked {
        let (c, r) = point_of(obj)?;
        let cell = (c as i64, r as i64);
        if valid.contains(&cell) {
            focus = Some(cell);
            break;
        }
    }
    if focus.is_none() && !valid.is_empty() {
        let n = valid.len() as f64;
        let center_c: f64 = valid.iter().map(|(c, _)| *c as f64).sum::<f64>() / n;
        let center_r: f64 = valid.iter().map(|(_, r)| *r as f64).sum::<f64>() / n;
        // min(key=((dc^2+dr^2), r, c))
        let mut best: Option<(f64, i64, i64)> = None;
        for (c, r) in &valid {
            let d = (*c as f64 - center_c).powi(2) + (*r as f64 - center_r).powi(2);
            let key = (d, *r, *c);
            best = match best {
                None => Some(key),
                Some(current) => {
                    let better = key.0 < current.0
                        || (key.0 == current.0
                            && (key.1 < current.1 || (key.1 == current.1 && key.2 < current.2)));
                    if better {
                        Some(key)
                    } else {
                        Some(current)
                    }
                }
            };
        }
        if let Some((_, r, c)) = best {
            focus = Some((c, r));
        }
    }
    if focus.is_none() {
        if let Some(obj) = linked.first() {
            let (c, r) = point_of(obj)?;
            focus = Some((c as i64, r as i64));
        }
    }

    item.insert("linked_objects".to_string(), Value::Array(linked_objects));
    item.insert("scan_cell_count".to_string(), json!(live.len()));
    item.insert("occupancy_state".to_string(), json!(occupancy));
    item.insert("can_delete".to_string(), json!(exact));
    item.insert("occupied_cells".to_string(), json!(cells.len()));
    item.insert(
        "focus_bounds".to_string(),
        if exact {
            cells_bounds_value(&cells).unwrap_or_else(|| Value::Object(bounds.clone()))
        } else {
            Value::Object(bounds.clone())
        },
    );
    if let Some((c, r)) = focus {
        item.insert("focus_col".to_string(), json!(c));
        item.insert("focus_row".to_string(), json!(r));
    }

    let record_value = Value::Object(item.clone());
    if !item.contains_key("registry_members") {
        let entry = member(&record_value)?;
        item.insert("registry_members".to_string(), Value::Array(vec![entry]));
    }
    let name_is_native = item
        .get("name")
        .and_then(Value::as_str)
        .map(|s| s.starts_with("原生登记"))
        .unwrap_or(false);
    if occupancy == "object-only" && name_is_native {
        item.insert("name".to_string(), json!("仅剩对象的登记区域"));
    }
    if !item.contains_key("name") {
        item.insert(
            "name".to_string(),
            json!(if occupancy == "object-only" {
                "仅剩对象的登记区域"
            } else {
                "原生登记区域"
            }),
        );
    }

    Ok(Value::Object(item))
}

fn id_of(obj: &Map<String, Value>) -> String {
    match obj.get("id") {
        Some(value) => py_str(value),
        None => String::new(),
    }
}

// ───────────────────────── display_regions ─────────────────────────

/// `display_regions` — collapse redundant overlays, keeping the originals.
pub fn display_regions(
    records: &[Value],
    objects: &[Value],
    observations: &[Value],
) -> Result<(Vec<Value>, Vec<Value>)> {
    let mut items: Vec<Value> = Vec::with_capacity(records.len());
    for record in records {
        items.push(decorate(record, objects)?);
    }

    let mut result: Vec<Value> = Vec::new();
    let mut used: BTreeSet<i64> = BTreeSet::new();

    for observation in observations {
        let obs = as_object(observation, "observation")?;
        let slot = py_int(required(obs, "native_record_index")?)?;
        let source = items.iter().find(|item| {
            item.as_object()
                .and_then(|o| o.get("record_index"))
                .and_then(|v| py_int(v).ok())
                .map(|v| v == slot)
                .unwrap_or(false)
        });
        let Some(source) = source else { continue };

        // `{**source, **observation}`
        let mut merged = as_object(source, "source")?.clone();
        for (key, value) in obs {
            merged.insert(key.clone(), value.clone());
        }
        let verified = decorate(&Value::Object(merged), objects)?;
        let exact_cells = mask_cells(&verified);
        if !exact_mask(&verified) {
            continue;
        }

        let source_obj = as_object(source, "source")?;
        let mut members = vec![member(source)?];
        used.insert(slot);

        for other in &items {
            let other_obj = as_object(other, "other")?;
            let index = match other_obj.get("record_index") {
                Some(value) => py_int(value)?,
                None => -1,
            };
            let live: Cells = match other_obj.get("_live_cells") {
                Some(Value::Array(points)) => {
                    let mut set = Cells::new();
                    for point in points {
                        if let Value::Array(pair) = point {
                            if pair.len() >= 2 {
                                set.insert((py_int(&pair[0])?, py_int(&pair[1])?));
                            }
                        }
                    }
                    set
                }
                _ => Cells::new(),
            };
            if used.contains(&index) || live.is_empty() || !live.is_subset(&exact_cells) {
                continue;
            }
            let mut outside = false;
            if let Some(Value::Array(linked)) = other_obj.get("linked_objects") {
                for obj in linked {
                    let linked_obj = as_object(obj, "linked")?;
                    let (c, r) = point_of(linked_obj)?;
                    if !exact_cells.contains(&(c as i64, r as i64)) {
                        outside = true;
                        break;
                    }
                }
            }
            if outside {
                continue;
            }
            members.push(member(other)?);
            used.insert(index);
        }

        members.sort_by_key(|value| {
            value
                .as_object()
                .and_then(|o| o.get("index"))
                .and_then(|v| py_int(v).ok())
                .unwrap_or(-1)
        });

        let mut verified_obj = as_object(&verified, "verified")?.clone();
        verified_obj.insert(
            "registry_members".to_string(),
            Value::Array(members.clone()),
        );
        verified_obj.insert("overlap_count".to_string(), json!(members.len() as i64 - 1));
        let _ = source_obj;
        result.push(Value::Object(verified_obj));
    }

    // Ordered grouping: Python iterates `dict.values()` in first-insertion order,
    // so a Vec of (key, group) is used instead of a HashMap.
    let mut pending: Vec<((Option<f64>, Option<f64>), Vec<Value>)> = Vec::new();
    let mut empty: Vec<Value> = Vec::new();

    for item in &items {
        let obj = as_object(item, "item")?;
        let index = match obj.get("record_index") {
            Some(value) => py_int(value)?,
            None => -1,
        };
        if used.contains(&index) {
            continue;
        }
        let has_live = match obj.get("_live_cells") {
            Some(Value::Array(points)) => !points.is_empty(),
            _ => false,
        };
        let has_linked = match obj.get("linked_objects") {
            Some(Value::Array(linked)) => !linked.is_empty(),
            _ => false,
        };
        if !has_live && !has_linked {
            empty.push(member(item)?);
            continue;
        }
        let key = (
            obj.get("native_anchor_col").and_then(|v| py_float(v).ok()),
            obj.get("native_anchor_row").and_then(|v| py_float(v).ok()),
        );
        match pending.iter_mut().find(|(existing, _)| *existing == key) {
            Some((_, group)) => group.push(item.clone()),
            None => pending.push((key, vec![item.clone()])),
        }
    }

    for (_, group) in pending {
        if group.len() == 1 {
            result.push(group[0].clone());
            continue;
        }

        let mut cells: Cells = Cells::new();
        let mut live: Cells = Cells::new();
        let mut window_points: Cells = Cells::new();
        for item in &group {
            cells.extend(mask_cells(item));
            let obj = as_object(item, "item")?;
            if let Some(Value::Array(points)) = obj.get("_live_cells") {
                for point in points {
                    if let Value::Array(pair) = point {
                        if pair.len() >= 2 {
                            live.insert((py_int(&pair[0])?, py_int(&pair[1])?));
                        }
                    }
                }
            }
            let bounds = as_object(required(obj, "candidate_bounds")?, "candidate_bounds")?;
            let col = py_int(required(bounds, "col")?)?;
            let row = py_int(required(bounds, "row")?)?;
            let width = py_int(required(bounds, "width")?)?;
            let height = py_int(required(bounds, "height")?)?;
            window_points.insert((col, row));
            window_points.insert((col + width - 1, row + height - 1));
        }

        let window = cells_bounds(&window_points)
            .map(|(col, row, width, height)| json!({"col": col, "row": row, "width": width, "height": height}))
            .unwrap_or(Value::Null);

        let mut grouped = as_object(&group[0], "group[0]")?.clone();
        if let Value::Object(win) = &window {
            for (key, value) in win {
                grouped.insert(key.clone(), value.clone());
            }
        }
        if let Value::Object(encoded) = encode_mask(&cells) {
            for (key, value) in encoded {
                grouped.insert(key, value);
            }
        }
        grouped.insert("candidate_bounds".to_string(), window.clone());

        let file = format!(
            "native_group_{}",
            group
                .iter()
                .map(|item| {
                    member(item)
                        .ok()
                        .and_then(|m| {
                            m.as_object()
                                .and_then(|o| o.get("index"))
                                .and_then(|v| py_int(v).ok())
                        })
                        .unwrap_or(-1)
                        .to_string()
                })
                .collect::<Vec<_>>()
                .join("_")
        );
        grouped.insert("file".to_string(), json!(file));
        grouped.insert("name".to_string(), json!("重叠登记区域（归属待确认）"));
        grouped.insert("record_index".to_string(), json!(-1));
        grouped.insert("native_record_index".to_string(), json!(-1));
        grouped.insert(
            "_live_cells".to_string(),
            Value::Array(live.iter().map(|(c, r)| json!([c, r])).collect()),
        );
        grouped.insert(
            "mask_source".to_string(),
            json!("native-material-neighborhood"),
        );
        grouped.insert("mask_confidence".to_string(), json!("conservative"));
        let mut group_members = Vec::new();
        for item in &group {
            group_members.push(member(item)?);
        }
        grouped.insert("registry_members".to_string(), Value::Array(group_members));

        result.push(decorate(&Value::Object(grouped), objects)?);
    }

    for item in &mut result {
        if let Value::Object(obj) = item {
            obj.remove("_live_cells");
        }
    }

    Ok((result, empty))
}
