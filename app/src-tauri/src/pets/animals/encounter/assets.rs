//! Check installed scene resources without loading textures into the game.
//! All paths come from this build's catalog, never from a UI request.
use super::{Encounter, ALL};
use std::{
    collections::BTreeMap,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::SystemTime,
};
use Encounter::*;
const MONSTERS: &str = "gfx/MonstersDLC/spine/characters";
const BASE: &str = "gfx/Spine/characters";
const WOOD: &str = "gfx/WonderWoodDLC/spine/characters/ww_high_priest";

struct Checked {
    stamp: (u64, SystemTime),
    ok: bool,
}
#[derive(Default)]
struct Cache {
    root: PathBuf,
    files: BTreeMap<PathBuf, Checked>,
}
static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();

fn png(path: &Path, length: u64) -> bool {
    let Ok(mut f) = std::fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 24];
    let mut end = [0u8; 12];
    if length < 57
        || f.read_exact(&mut header).is_err()
        || f.seek(SeekFrom::End(-12)).is_err()
        || f.read_exact(&mut end).is_err()
    {
        return false;
    }
    let dim = |i: usize| u32::from_be_bytes(header[i..i + 4].try_into().unwrap());
    &header[..16] == b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"
        && (1..=16384).contains(&dim(16))
        && (1..=16384).contains(&dim(20))
        && &end == b"\0\0\0\0IEND\xaeB`\x82"
}
fn model(raw: &[u8], required: &[&str]) -> bool {
    let Ok(data) = serde_json::from_slice::<serde_json::Value>(raw) else {
        return false;
    };
    data["bones"].as_array().is_some_and(|v| !v.is_empty())
        && data["skins"].as_object().is_some_and(|v| !v.is_empty())
        && required.iter().all(|k| data["animations"][k].is_object())
}

impl Cache {
    fn valid(&mut self, rel: &str, moves: &[&str]) -> bool {
        let path = self.root.join(rel);
        let Some(stamp) = path
            .metadata()
            .ok()
            .filter(|m| m.is_file() && m.len() > 0)
            .and_then(|m| Some((m.len(), m.modified().ok()?)))
        else {
            return false;
        };
        if let Some(check) = self.files.get(&path).filter(|s| s.stamp == stamp) {
            return check.ok;
        }
        let ok = if rel.ends_with(".png") {
            png(&path, stamp.0)
        } else if !moves.is_empty() {
            stamp.0 <= 16_777_216 && std::fs::read(&path).is_ok_and(|v| model(&v, moves))
        } else {
            stamp.0 <= 131072
                && std::fs::read_to_string(&path).is_ok_and(|v| {
                    roxmltree::Document::parse(v.trim_start_matches('\u{feff}'))
                        .is_ok_and(|d| d.root_element().has_tag_name("root"))
                })
        };
        self.files.insert(path, Checked { stamp, ok });
        ok
    }
    fn animation(
        &mut self,
        folder: &str,
        file: &str,
        moves: &[&str],
        textures: &[&str],
    ) -> Option<String> {
        let model = format!("{folder}/{file}.json");
        if !self.valid(&model, moves) {
            return Some(model);
        }
        textures
            .iter()
            .map(|v| format!("{folder}/{v}.png"))
            .find(|s| !self.valid(s, &[]))
    }
    fn missing(&mut self, rule: Encounter) -> Option<String> {
        let pack = |directory: &str| format!("{MONSTERS}/{directory}");
        match rule {
            Kraken => {
                let root = "data/Components";
                for file in [
                    "TentaclesSpawner",
                    "Kraken/KrakenTentaclesSpawner",
                    "Kraken/WaterRipper",
                ]
                .into_iter()
                .map(str::to_owned)
                .chain(super::PARTS.iter().map(|name| format!("Kraken/{name}")))
                {
                    let rel = format!("{root}/{file}.xml");
                    if !self.valid(&rel, &[]) {
                        return Some(rel);
                    }
                }
                self.animation(
                    &pack("Kraken"),
                    "Kraken",
                    &["body_idle", "death"],
                    &["kraken_tex"],
                )
                .or_else(|| self.missing(Arm))
            }
            Sphinx => self.animation(
                &pack("ScorpioSphinx"),
                "ScorpioSphinx",
                &["sleep", "sleep_to_idle", "spawn", "death"],
                &["ScorpioSphinx_tex"],
            ),
            Captain => self.animation(
                &pack("captain_octopus"),
                "captain_octopus",
                &["idle_01", "attack", "death"],
                &["Pirate_captain_tex"],
            ),
            Arm | StrongArm => self.animation(
                &pack("tentacle"),
                "tentacle",
                &["idle", "arrive", "hide"],
                &["tentacle_tex"],
            ),
            Priest => self
                .animation(
                    WOOD,
                    "high_priest",
                    &["idle", "attack_close", "death"],
                    &["magic_turtle_01", "magic_turtle_glow"],
                )
                .or_else(|| self.animation(WOOD, "bubble", &["on"], &["bubble"])),
            Beetle => {
                let root = format!("{BASE}/Biom_beatles/greate_mother");
                // The shipped second-stage filename really is "moter".
                self.animation(
                    &root,
                    "greate_mother",
                    &["idle", "put_egg"],
                    &["greate_mother_texture"],
                )
                .or_else(|| {
                    self.animation(
                        &root,
                        "greate_moter_ground",
                        &["idle", "death"],
                        &["greate_mother_ground_texture"],
                    )
                })
            }
            Shaman => self.animation(
                &format!("{BASE}/goblins"),
                "goblins",
                &["shaman_main"],
                &["head", "arm1_1"],
            ),
            Worm => self
                .animation(
                    &format!("{BASE}/worm"),
                    "worm",
                    &["walk3"],
                    &["worm_1jaw", "worm_4jaw"],
                )
                .or_else(|| {
                    self.animation(
                        &format!("{BASE}/worm/worm_main"),
                        "worm_main",
                        &["worm_main"],
                        &["worm_main"],
                    )
                }),
        }
    }
}

pub(super) fn issues(dir: Option<&Path>) -> BTreeMap<Encounter, String> {
    let (Some(dir), Ok(mut cache)) = (
        dir,
        CACHE.get_or_init(|| Mutex::new(Cache::default())).lock(),
    ) else {
        return ALL
            .into_iter()
            .map(|r| (r, "请先核实本机游戏目录和动画资源。".into()))
            .collect();
    };
    if cache.root != dir {
        cache.files.clear();
        cache.root = dir.into()
    }
    ALL.into_iter()
        .filter_map(|r| {
            cache.missing(r).map(|f| {
                (
                    r,
                    format!("未核实本机资源 {f}。请检查游戏文件和已安装的资料包。"),
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scene_animation_must_match_its_own_states() {
        let tiny = br#"{"skins":{"default":{}},"bones":[{}],"animations":{"idle":{},"death":{}}}"#;
        assert!(model(tiny, &["idle", "death"]));
        assert!(!model(tiny, &["sleep"]));
        assert!(!model(&tiny[..tiny.len() - 1], &["idle"]));
        assert_eq!(issues(None).len(), ALL.len());
    }
}
