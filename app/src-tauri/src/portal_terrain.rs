//! One read-only terrain snapshot for the scene editor. Keep full column indices
//! even when the client requests a smaller image.
use super::runtime_checks::{read_layers, Layers};
use serde_json::{json, Value};

fn finalize_snapshot(
    mut result: Value,
    stable: bool,
    signature: String,
    pid: u32,
) -> Result<Value, String> {
    if !stable {
        return Err("读取期间地图已变化，请重新预览".into());
    }
    result["signature"] = json!(signature);
    result["pid"] = json!(pid);
    Ok(result)
}

pub(super) fn snapshot(max_width: Option<i32>, max_height: Option<i32>, clock: bool) -> Value {
    let result = (|| -> Result<Value, String> {
        let mut process =
            ctw_memory::LiveProcess::attach(super::GAME_EXE).map_err(|e| e.to_string())?;
        let base = process.base;
        let dims = super::map_dimensions(&mut process, base)?;
        let (data, _, width, height, world_w, world_h) = dims;
        let layers = read_layers(&mut process, base, dims)?;
        let mut result = profile(
            &layers,
            width as usize,
            height as usize,
            max_width,
            max_height,
        );
        let roster = super::read_dwarves_from(&mut process);
        result["dwarves"] = json!(super::map_markers(
            &roster,
            process.pid,
            width as u32,
            height as u32,
            world_w / width as f32,
            world_h / height as f32
        ));
        result["dwarves_warning"] = json!(roster.warning.or(roster.error));
        if clock {
            let time = super::read_time_from(&mut process);
            if time.ok && time.pid == Some(process.pid) {
                result["phase"] = json!(time.phase);
            }
        }
        result["world_session"] = json!(super::world_session::identity(process.pid,base,dims));
        let signature = super::map_signature(data, width, height, world_w, world_h);
        finalize_snapshot(
            result,
            super::map_source_unchanged(&mut process, base, dims),
            signature,
            process.pid,
        )
    })();
    result.unwrap_or_else(|error| json!({"ok":false,"state":"unavailable","error":error}))
}

pub(super) fn profile(
    layers: &Layers,
    width: usize,
    height: usize,
    max_width: Option<i32>,
    max_height: Option<i32>,
) -> Value {
    let gw = max_width.unwrap_or(240).clamp(1, width as i32) as usize;
    let gh = max_height.unwrap_or(140).clamp(1, height as i32) as usize;
    let mut surface = vec![-1_i32; width];
    let mut water = vec![0_i64; width];
    let mut grid = vec![vec![b'0'; gw]; gh];
    let mut occupied = 0;
    for x in 0..width {
        let mut seen = false;
        for y in 0..height {
            let idx = y * width + x;
            if layers.w2[idx] == 65535 {
                continue;
            }
            if !seen {
                seen = true;
                if y > 0 {
                    surface[x] = (y - 1) as i32;
                    water[x] = layers.water[idx - width] & 31;
                }
            }
            // Inverse of the half-open source intervals [i*w/gw, (i+1)*w/gw).
            let marker = &mut grid[((y + 1) * gh - 1) / height][((x + 1) * gw - 1) / width];
            if *marker == b'0' {
                occupied += 1;
                *marker = b'1';
            }
        }
    }
    let rows: Vec<_> = grid
        .into_iter()
        .map(|row| String::from_utf8(row).unwrap())
        .collect();
    json!({"ok":true,"state":"verified","width":width,"height":height,
        "surface_rows":surface,"surface_water":water,
        "grid_width":gw,"grid_height":gh,"rows":rows,"occupied_count":occupied})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stale_snapshot_is_rejected_without_returning_partial_preview() {
        let partial = json!({"ok": true, "rows": ["111"], "occupied_count": 3});
        let error = finalize_snapshot(partial, false, "stale".into(), 7).unwrap_err();
        assert!(error.contains("重新预览"));
    }

    #[test]
    fn verified_snapshot_commits_signature_only_after_stability_check() {
        let partial = json!({"ok": true, "rows": ["000"]});
        let result = finalize_snapshot(partial, true, "current".into(), 7).unwrap();
        assert_eq!(result["signature"], "current");
        assert_eq!(result["pid"], 7);
        assert_eq!(result["rows"], json!(["000"]));
    }

    #[test]
    fn ground_above_first_inner_layer_and_uneven_grid_bins() {
        let mut data = Layers {
            front: vec![1; 15],
            w2: vec![65535; 15],
            bg: vec![0; 15],
            water: vec![0; 15],
            explored: vec![1; 15],
        };
        for i in [0, 5, 7, 14] {
            data.w2[i] = 0;
        }
        data.water[2] = 37;
        let view = profile(&data, 5, 3, Some(2), Some(2));
        assert_eq!(view["surface_rows"], json!([-1, -1, 0, -1, 1]));
        assert_eq!(view["surface_water"], json!([0, 0, 5, 0, 0]));
        assert_eq!(view["rows"], json!(["10", "11"]));
        assert_eq!(view["occupied_count"], 3);
        let full = profile(&data, 5, 3, Some(1000), Some(1000));
        assert_eq!(full["rows"], json!(["10000", "10100", "00001"]));
        assert_eq!(full["occupied_count"], 4);
        assert_eq!(
            profile(&data, 5, 3, Some(0), Some(-1))["rows"],
            json!(["1"])
        );
    }
}
