//! An observed house stores a pet action marker just after its outer end
//! link. The pet's first field is the house transform marker. Neither a
//! serial number nor a matching cell is a substitute for these two facts.
use crate::save_objects::{Cursor, Object, Record};
use serde::Serialize;
use std::{collections::HashMap, ops::Range};

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize)]
pub struct Pair {
    pub pet: u32,
    pub house: u32,
}

pub(super) struct Ref {
    serial: u32,
    species: String,
    home: u64,
    animal: u64,
    home_at: usize,
    animal_at: usize,
}

fn marker(data: &[u8], at: usize) -> Option<u64> {
    let value = u64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?);
    (!matches!(value, 0 | u64::MAX)).then_some(value)
}

pub(super) fn pet(data: &[u8], range: Range<usize>, id: &str, serial: u32) -> Option<Ref> {
    let raw = data.get(range.clone())?;
    let size = id.len() + 5;
    let name = raw.get(..size)?;
    let mut tags = raw
        .get(size..)?
        .windows(size)
        .enumerate()
        .filter(|(_, b)| *b == name);
    let inner = tags.next()?.0 + size;
    let tail = tags.next()?.0 + size;
    if tags.next().is_some()
        || inner < size + 26
        || tail < inner + size + 118
        || raw.get(inner - 18..inner - 14)? != 0x7fff_ffffu32.to_le_bytes()
        || raw.get(inner - 6..inner)? != [0, 255, 255, 255, 255, 0]
        || raw.get(tail + size..tail + size + 2)? != [0, 0]
    {
        return None;
    }
    let home_at = range.start + size;
    let animal_at = range.start + inner - 14;
    Some(Ref {
        serial,
        species: id.to_owned(),
        home: marker(data, home_at)?,
        animal: marker(data, animal_at)?,
        home_at,
        animal_at,
    })
}

// Known creature parameters of these exact house definitions. Custom names,
// alternate records, unknown state layouts and ambiguous markers stay unpaired.
pub(super) fn house(data: &[u8], obj: &Object, record: &Record) -> Option<Ref> {
    let species = match obj.id.as_str() {
        "imp_pet_house" => "imp_pet",
        "cat_pet_house" => "catowl_pet",
        "crip_cat_pet_house" => "crip_catowl_pet",
        "basilisk_pet_house" | "primal_pet_house" => "basilisk_pet",
        _ => return None,
    };
    let mut c = Cursor {
        pos: record.bytes.start,
        data: data.get(..record.bytes.end)?,
    };
    if !c.name(false, false).ok()?.eq_ignore_ascii_case(&obj.id)
        || c.record_end(96).ok()? != record.bytes.end
    {
        return None;
    }
    let animal_at = c.pos;
    let animal = marker(c.data, animal_at)?;
    c.take(8).ok()?;
    if c.byte().ok()? > 1
        || !c.float().ok()?.is_finite()
        || !c.name(false, false).ok()?.eq_ignore_ascii_case(&obj.id)
        || c.byte().ok()? > 1
        || c.number().ok()? != u32::MAX
        || c.number().ok()? != 0x7fff_ffff
        || c.pos != record.placement.marker_at
    {
        return None;
    }
    let home = marker(c.data, c.pos)?;
    if home != obj.marker || home == animal {
        return None;
    }
    Some(Ref {
        serial: obj.serial,
        species: species.into(),
        home,
        animal,
        home_at: c.pos,
        animal_at,
    })
}

pub(super) fn match_pairs(data: &[u8], pets: Vec<Ref>, houses: Vec<Ref>) -> Vec<Pair> {
    if pets.is_empty() || houses.is_empty() {
        return vec![];
    }
    let mut lookup = HashMap::new();
    let mut hits = HashMap::new();
    let mut prefix = vec![false; 65536];
    for h in &houses {
        lookup
            .entry((h.home, h.animal))
            .and_modify(|v| *v = None)
            .or_insert(Some(h));
        for id in [h.home, h.animal] {
            prefix[id as u16 as usize] = true;
            hits.insert(id, (0usize, [0usize; 2]));
        }
    }
    // Extra matches in unknown parts of the file are grounds to abstain.
    for (at, b) in data.windows(8).enumerate() {
        if !prefix[u16::from_le_bytes([b[0], b[1]]) as usize] {
            continue;
        }
        if let Some((n, positions)) = hits.get_mut(&u64::from_le_bytes(b.try_into().unwrap())) {
            if *n < 2 {
                positions[*n] = at;
            }
            *n += 1;
        }
    }
    let mut out = vec![];
    for p in pets {
        let Some(Some(h)) = lookup.get(&(p.home, p.animal)) else {
            continue;
        };
        let exact = |key, a, b| hits.get(&key) == Some(&(2, [a, b]));
        if p.species == h.species
            && exact(p.home, h.home_at, p.home_at)
            && exact(p.animal, h.animal_at, p.animal_at)
        {
            out.push(Pair {
                pet: p.serial,
                house: h.serial,
            });
        }
    }
    out.sort_unstable_by_key(|pair| pair.pet);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save_objects::{inhabitants::inspect, removal_protection};
    #[test]
    fn two_markers_and_matching_species_are_required() {
        let m1 = 0x96c0_8416_6ed7_a1eeu64;
        let m2 = 0x3621_c3f7_4450_a2b2u64;
        let mut data = vec![0; 128];
        for (i, v) in [(9, m1), (21, m2), (57, m2), (78, m1)] {
            data[i..i + 8].copy_from_slice(&v.to_le_bytes());
        }
        let row = |serial, s: &str, home_at, animal_at| Ref {
            serial,
            species: s.into(),
            home: m1,
            animal: m2,
            home_at,
            animal_at,
        };
        let test = |raw: &[u8], s: &str| {
            match_pairs(
                raw,
                vec![row(12, s, 78, 57)],
                vec![row(11, "imp_pet", 9, 21)],
            )
        };
        assert_eq!(test(&data, "imp_pet"), vec![Pair { pet: 12, house: 11 }]);
        assert!(test(&data, "basilisk_pet").is_empty());
        for i in [9, 21, 57, 78] {
            let mut bad = data.clone();
            bad[i] ^= 1;
            assert!(test(&bad, "imp_pet").is_empty());
        }
        data[110..118].copy_from_slice(&m2.to_le_bytes());
        assert!(test(&data, "imp_pet").is_empty());
    }

    #[test]
    fn configured_links_do_not_depend_on_proximity() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut count = [0; 4];
        for path in paths.split('|').filter(|p| !p.is_empty()) {
            let bytes = std::fs::read(path).unwrap();
            let info = inspect(&bytes).unwrap();
            count[0] += 1;
            count[1] += info.pets.len();
            count[2] += info.houses.len();
            count[3] += info.links.len();
            for pair in &info.links {
                let pet = info.pets.iter().find(|p| p.serial == pair.pet).unwrap();
                let home = info.houses.iter().find(|p| p.serial == pair.house).unwrap();
                eprintln!(
                    "{} #{} ({},{}) linked to {} #{} ({},{})",
                    pet.id, pair.pet, pet.col, pet.row, home.id, pair.house, home.col, home.row
                );
                assert!(removal_protection(&bytes, &[home.serial])
                    .unwrap()
                    .contains_key(&home.serial));
            }
            if info
                .pets
                .iter()
                .any(|p| p.id == "imp_pet" && p.serial == 300655)
                && info.houses.iter().any(|p| p.serial == 285623)
            {
                assert_eq!(
                    info.links,
                    vec![Pair {
                        pet: 300655,
                        house: 285623
                    }]
                );
            }
        }
        eprintln!("worlds/pets/houses/reciprocal {count:?}");
    }
}
