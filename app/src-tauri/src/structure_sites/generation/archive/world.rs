//! Long-lived identity. A session token remains mandatory for every IPC call,
//! but no process id, address or cached room list index goes into this key.
use super::*;
use crate::active_profile::Profile;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::structure_sites) struct Scope {
    profile: String,
    slot: u32,
    game: u32,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) cell: u32,
}

impl Scope {
    pub(in crate::structure_sites) fn current(p: &mut LiveProcess, owner: &Owner) -> Result<Self> {
        let d = owner.require(p)?;
        let source = Profile::read(p, p.base)?;
        let (slot, game) = (source.slot, source.game);
        // Keep the existing folder name. The sub-world is already in Scope.
        let profile = source.slot_key(d).ok_or("无法确认存档来源")?;
        let cell = (d.4 / d.2 as f32) as u32;
        if cell == 0
            || d.5 != cell as f32 * d.3 as f32
            || owner.require(p)? != d
            || Profile::read(p, p.base)? != source
        {
            return Err(CHANGED.into());
        }
        Ok(Self {
            profile,
            slot,
            game,
            width: d.2 as usize,
            height: d.3 as usize,
            cell,
        })
    }

    pub(in crate::structure_sites) fn folder(&self, root: &Path) -> Result<PathBuf> {
        Ok(root.join(hash(self)?))
    }

    #[cfg(test)]
    pub(in crate::structure_sites) fn verify_save(&self, f: &Frame) {
        let base = PathBuf::from(std::env::var_os("APPDATA").unwrap())
            .join("dekovir")
            .join("CraftTheWorld")
            .join("saves");
        let path = base
            .join(format!("slot{}", self.slot))
            .join(format!("game{}.sav", self.game));
        let bytes = crate::save_map::stable_file(&path).expect("active slot");
        let map = ctw_structure::save_map::decode(&bytes).unwrap();
        assert_eq!((map.width, map.height), (self.width, self.height));
        let matched = map
            .tiles
            .iter()
            .zip(&f.tiles)
            .filter(|(a, b)| a == b)
            .count();
        eprintln!(
            "Active save slot {} game {} · {matched}/{} material pairs match the last autosave",
            self.slot,
            self.game,
            map.tiles.len()
        );
        assert!(matched * 10 > map.tiles.len() * 9);
    }

    #[cfg(test)]
    pub(in crate::structure_sites) fn sample(slot: u32, game: u32, frame: &Frame) -> Self {
        Self {
            profile: "test".into(),
            slot,
            game,
            width: frame.width,
            height: frame.tiles.len() / frame.width,
            cell: 60,
        }
    }
}

pub(super) type Landmark = [u32; 5];
pub(super) fn landmark(r: &Registration) -> Landmark {
    let b = r.bounds;
    [
        r.kind,
        b.col as u32,
        b.row as u32,
        b.width as u32,
        b.height as u32,
    ]
}

// UnderRoom ordering may change and the game can re-create a room on reload.
// Use geometry, not indices or discovery flags. For worlds without distinctive
// rooms, also require distributed terrain witnesses outside our own edits.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Witness {
    rooms: BTreeSet<Landmark>,
    samples: Vec<(usize, u16, u16)>,
}

impl Witness {
    pub(super) fn capture(f: &Frame) -> Self {
        let rooms = f.registrations.iter().map(landmark).collect();
        let mut samples = Vec::new();
        let area = f.tiles.len();
        let parts = area.min(384);
        for i in 0..parts {
            let start = i * area / parts;
            let end = (i + 1) * area / parts;
            if let Some(j) = (start..end).find(|&j| f.tiles[j] != (EMPTY, EMPTY)) {
                let (a, b) = f.tiles[j];
                samples.push((j, a, b));
            }
        }
        Self { rooms, samples }
    }

    pub(super) fn matches(&self, f: &Frame, edits: impl Iterator<Item = [u16; 7]>) -> bool {
        if self.samples.len() > 384 || self.rooms.len() > 4096 {
            return false;
        }
        let live: BTreeSet<_> = f.registrations.iter().map(landmark).collect();
        if !self.rooms.is_subset(&live) {
            return false;
        }
        // Room geometry normally survives even massive excavation. Additional
        // registrations are allowed and separately protect their own cells.
        if self.rooms.len() >= 2 {
            return true;
        }
        // A large placement can affect most samples in a small world.
        // Undo only still-matching, non-retired sides on a private copy of
        // the sampled values. Never turn unrelated changed cells into hits.
        let mut comparison = BTreeMap::new();
        for &(pos, _, _) in &self.samples {
            let Some(&tile) = f.tiles.get(pos) else {
                return false;
            };
            if comparison.insert(pos, tile).is_some() {
                return false;
            }
        }
        for [x, y, a, b, c, d, skip] in edits {
            if x as usize >= f.width || y as usize >= f.tiles.len() / f.width {
                return false;
            }
            let pos = y as usize * f.width + x as usize;
            if let Some(tile) = comparison.get_mut(&pos) {
                if skip & 1 == 0 && tile.0 == c {
                    tile.0 = a;
                }
                if skip & 2 == 0 && tile.1 == d {
                    tile.1 = b;
                }
            }
        }
        let mut distinct = BTreeSet::new();
        let mut hits = 0;
        for &(pos, a, b) in &self.samples {
            if f.tiles[pos] == (a, b) || comparison.get(&pos) == Some(&(a, b)) {
                distinct.insert((a, b));
                hits += 1;
            }
        }
        hits >= 16 && distinct.len() >= 3 && hits * 4 >= self.samples.len() * 3
    }
}
