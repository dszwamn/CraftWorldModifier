//! Site checks for actors that require more than an ordinary empty cell.
use super::{HashSet, LiveProcess, Observation, PetCell};
use crate::runtime_checks::Layers;
use std::collections::BTreeMap;

pub(super) fn caves(
    ground: &[u8],
    width: i32,
    gate: Option<PetCell>,
    level: i32,
    actors: &[Observation],
) -> Vec<u8> {
    // Components/DigWormSpawner.xml: depth 20, warehouse distance 30,
    // neighbour distance 40, required level 6, max population 3.
    let worms: Vec<_> = actors
        .iter()
        .filter(|v| v.species == Some("worm_dig") && v.alive)
        .collect();
    let count_ok = level >= 6 && worms.len() < 3;
    ground
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            if v != b'+' {
                return v;
            }
            let x = i as i32 % width;
            let y = i as i32 / width;
            let dist2 = |p: PetCell| i64::from(p.col - x).pow(2) + i64::from(p.row - y).pow(2);
            if count_ok
                && gate.is_some_and(|p| y - p.row >= 20 && dist2(p) >= 900)
                && worms
                    .iter()
                    .all(|a| a.pos.is_some_and(|p| dist2(p) >= 1600))
            {
                b'+'
            } else {
                b'-'
            }
        })
        .collect()
}

pub(super) fn cave_level(p: &mut LiveProcess) -> i32 {
    let base = p.base;
    let path = p.image_path();
    ctw_game::Game::new(p, base)
        .read_xp(path.as_deref())
        .map_or(0, |v| v.1)
}

// The original underground generator places the head at h-5, over an
// existing 7x3 pool with a granite rim and floor. Never create a pool here.
// Generated pools can settle, so check for water mass instead of a guessed
// animation frame. Water codes use the low five bits for the water mass.
pub(super) fn lake(l: &Layers, names: &BTreeMap<u16, String>, w: i32, h: i32) -> Vec<u8> {
    let (Ok(w), Ok(h)) = (usize::try_from(w), usize::try_from(h)) else {
        return vec![];
    };
    let Some(n) = w.checked_mul(h).filter(|&n| n <= 200000) else {
        return vec![];
    };
    let mut result = vec![b'-'; n];
    if w < 11
        || h < 10
        || [l.front.len(), l.w2.len(), l.water.len(), l.explored.len()]
            .iter()
            .any(|&len| len != n)
    {
        return result;
    }
    let granite = names
        .iter()
        .filter_map(|(k, s)| (s == "granite").then_some(*k))
        .collect::<HashSet<_>>();
    if granite.len() != 1 {
        return result;
    }
    let solid =
        |i: usize| granite.contains(&(l.front[i] as u16)) && granite.contains(&(l.w2[i] as u16));
    let free = |i: usize| l.front[i] as u16 == u16::MAX && l.explored[i] == 1;
    for (i, x) in result.iter_mut().enumerate() {
        *x = if l.explored[i] != 1 {
            b'?'
        } else if l.front[i] as u16 != u16::MAX {
            b'#'
        } else if l.water[i] & 31 != 0 {
            b'~'
        } else {
            b'.'
        };
    }
    let y = h - 5;
    for x in 5..w - 5 {
        let at = |a, b| b * w + a;
        if !(x - 4..=x + 4).all(|u| solid(at(u, h - 1))) {
            continue;
        }
        if !(y + 1..h - 1).all(|v| {
            solid(at(x - 4, v))
                && solid(at(x + 4, v))
                && (x - 3..=x + 3).all(|u| {
                    let i = at(u, v);
                    free(i) && matches!(l.water[i], 143 | 159)
                })
        }) {
            continue;
        }
        if !(x - 3..=x + 3).all(|u| free(at(u, y)) && free(at(u, y - 1))) {
            continue;
        }
        if l.water[at(x, y)] & 31 != 0 {
            result[at(x, y)] = b'+';
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn digging_worm_requires_level_depth_distance_and_quota() {
        let (w, h) = (130, 80);
        let ground = vec![b'+'; w * h];
        let gate = PetCell { col: 40, row: 10 };
        let at = |x: usize, y: usize| x + y * w;
        let check = |lv, others: &[Observation]| caves(&ground, w as i32, Some(gate), lv, others);
        assert!(!check(5, &[]).contains(&b'+'));
        let map = check(6, &[]);
        assert_eq!(map[at(75, 29)], b'-');
        assert_eq!(map[at(40, 39)], b'-');
        assert_eq!(map[at(40, 40)], b'+');
        let worm = Observation {
            object: 1,
            serial: Some(7),
            pos: Some(PetCell { col: 40, row: 40 }),
            species: Some("worm_dig"),
            alive: true,
            mob: None,
        };
        let map = check(6, std::slice::from_ref(&worm));
        assert_eq!(map[at(79, 40)], b'-');
        assert_eq!(map[at(80, 40)], b'+');
        assert!(!check(6, &vec![worm; 3]).contains(&b'+'));
    }
    #[test]
    fn kraken_requires_all_three_rows_of_water_and_an_intact_pool() {
        let (w, h) = (40usize, 21usize);
        let n = w * h;
        let names = BTreeMap::from([(4u16, "granite".to_string())]);
        let mut l = Layers {
            front: vec![65535; n],
            w2: vec![65535; n],
            water: vec![0; n],
            bg: vec![0; n],
            explored: vec![1; n],
        };
        let ground = |l: &Layers| lake(l, &names, w as i32, h as i32);
        let center = (h - 5) * w + 18;
        l.water[center] = 143;
        assert!(!ground(&l).contains(&b'+'));
        for row in 1..=4 {
            for j in 0..=8 {
                let i = center + row * w + j - 4;
                if j == 0 || j == 8 || row == 4 {
                    l.front[i] = 4;
                    l.w2[i] = 4;
                } else {
                    l.water[i] = 159;
                }
            }
        }
        let map = ground(&l);
        assert_eq!(map[center], b'+');
        assert_eq!(map.iter().filter(|&&v| v == b'+').count(), 1);
        l.water[center + 2 * w + 3] = 0;
        assert!(!ground(&l).contains(&b'+'));
        l.water[center + 2 * w + 3] = 159;
        l.front[center + 4 * w + 1] = 65535;
        assert!(!ground(&l).contains(&b'+'));
        assert!(lake(&l, &names, 0, 0).is_empty());
    }
}
