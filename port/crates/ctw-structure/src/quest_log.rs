//! Local quest journal. A save serializes a table of records, then an
//! independently counted list of the IDs shown in its journal. Missing IDs
//! or dropped records never establish completion or reward collection.
use crate::save_map::MAGICS;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub id: String,
    pub listed: bool,
    pub position: Option<usize>,
    pub title_key: String,
    pub description_key: String,
    pub experience: u32,
    pub rewards: Vec<(String, u32)>,
    pub requirements: Vec<Requirement>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Requirement {
    pub kind: &'static str,
    pub current: Option<u32>,
    pub goal: Option<u32>,
    pub points: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub research: Option<[u32; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tunnel: Option<Tunnel>,
}

/// Preserve evidence of changes even if a tunnel record still has the
/// same number of coordinates. The display sample is intentionally bounded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Tunnel {
    pub first_points: Vec<[u32; 2]>,
    pub unique: usize,
    pub horizontal: usize,
    pub vertical: usize,
    pub digest: String,
}
impl Tunnel {
    /// The save and the running world both store little-endian (x, y) pairs.
    /// A partial final pair must not turn into an apparently valid shorter run.
    pub fn decode(raw: &[u8]) -> Result<Self, &'static str> {
        if raw.len() % 8 != 0 || raw.len() / 8 > 200_000 {
            return Err("隧道坐标表不完整或超出范围");
        }
        Ok(Self::from_bytes(raw))
    }
    fn from_bytes(raw: &[u8]) -> Self {
        use sha2::{Digest, Sha256};
        let mut points = BTreeSet::new();
        let mut first_points = Vec::new();
        for pair in raw.chunks_exact(8) {
            let x = u32::from_le_bytes(pair[..4].try_into().unwrap());
            let y = u32::from_le_bytes(pair[4..].try_into().unwrap());
            if points.insert([x, y]) && first_points.len() < 12 {
                first_points.push([x, y]);
            }
        }
        let longest = |vertical: bool| {
            let mut top = 0;
            let mut current = 0;
            let mut previous = None;
            let mut pairs = points
                .iter()
                .map(|&[x, y]| if vertical { (x, y) } else { (y, x) })
                .collect::<Vec<_>>();
            pairs.sort_unstable();
            for (track, pos) in pairs {
                current = if pos > 0 && previous == Some((track, pos - 1)) {
                    current + 1
                } else {
                    1
                };
                previous = Some((track, pos));
                top = top.max(current);
            }
            top
        };
        Self {
            first_points,
            unique: points.len(),
            horizontal: longest(false),
            vertical: longest(true),
            digest: format!("{:x}", Sha256::digest(raw)),
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Journal {
    pub records: Vec<Entry>,
    pub listed: usize,
}
struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let end = self.pos.checked_add(n)?;
        let slice = self.data.get(self.pos..end)?;
        self.pos = end;
        Some(slice)
    }
    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }
    fn count(&mut self, max: usize) -> Option<usize> {
        let n = self.word()? as usize;
        (n <= max).then_some(n)
    }
    fn text(&mut self, limit: usize) -> Option<&'a str> {
        let len = self.count(limit)?;
        let raw = self.bytes(len)?.strip_suffix(&[0])?;
        let s = std::str::from_utf8(raw).ok()?;
        (!s.chars().any(char::is_control)).then_some(s)
    }
    fn id(&mut self) -> Option<&'a str> {
        let s = self.text(512)?;
        (!s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-/.:".contains(&b)))
        .then_some(s)
    }
    fn requirement(&mut self) -> Option<Requirement> {
        // Each requirement ends at an absolute file offset. Do not search
        // forward for the next localized name or assume a fixed record size.
        let end = self.count(self.data.len())?;
        let tag = self.bytes(4)?;
        let bytes = self.bytes(end.checked_sub(self.pos)?)?;
        let mut r = Reader {
            data: bytes,
            pos: 0,
        };
        let mut points = None;
        let mut tunnel = None;
        let mut research = None;
        let mut targets = Vec::new();
        let kind = match tag {
            [0xfd, 0xc6, 0x74, 0xb4] => "dig_property",
            [0x79, 0xcb, 0xe6, 0x02] => "house_activate",
            [0xd6, 0xae, 0x38, 0x3c] => "food_to_table",
            [0x21, 0xac, 0xf4, 0xdc] => "house_area",
            [0x83, 0xa0, 0x95, 0x7c] => "deep",
            [0xff, 0xf5, 0x0f, 0x3b] => "build_block",
            [0x29, 0xb6, 0x8b, 0x34] => "put_to_char_inv",
            [0x22, 0xe9, 0xea, 0x11] => "dig_res",
            [0x0b, 0x04, 0x51, 0xd3] => "collect",
            [0x51, 0xe3, 0xf8, 0x98] => "find_hidden",
            [0x75, 0xa7, 0x3e, 0x0f] => "craft",
            [0x81, 0x89, 0xe8, 0x19] => {
                r.word()?;
                "use_device"
            }
            [0x11, 0x89, 0x99, 0x7c] => {
                let types = r.count(4096)?;
                for _ in 0..types {
                    targets.push(r.word()?);
                }
                "kill"
            }
            [0xae, 0xea, 0x4b, 0x47] => {
                let n = r.count(200_000)?;
                let raw = r.bytes(n.checked_mul(8)?)?;
                points = Some(n as u32);
                tunnel = Some(Tunnel::decode(raw).ok()?);
                "dig_tunnel"
            }
            [0x01, 0x6d, 0x5b, 0xab] => {
                if bytes.len() == 8 {
                    let (position, group) = (r.word()?, r.word()?);
                    if position < 512 && group < 64 {
                        research = Some([position, group]);
                    }
                }
                "technology"
            }
            _ => "unknown",
        };
        // A tunnel's coordinate list may be longer than the required run.
        // It is not a count of completed contiguous blocks. Technology pairs
        // are identifiers, not a progress fraction.
        let (current, goal) = match kind {
            "unknown" | "technology" => (None, None),
            "dig_tunnel" => (None, Some(r.word()?)),
            _ => (Some(r.word()?), Some(r.word()?)),
        };
        if goal.is_some_and(|n| n == 0 || n > i32::MAX as u32)
            || current.is_some_and(|n| n > i32::MAX as u32)
        {
            return None;
        }
        Some(Requirement {
            kind,
            current,
            goal,
            points,
            research,
            targets,
            tunnel,
        })
    }
    fn record(&mut self, links: &mut Vec<usize>) -> Option<Entry> {
        let h = self.bytes(25)?;
        if h[..9] != [0; 9]
            || h[9] > 1
            || h[9] != h[13]
            || h[10] > 1
            || h[11] > 1
            || h[14] > 1
            || h[16] > 1
        {
            return None;
        }
        let listed = h[9] == 1;
        let experience = self.word()?;
        let n = self.count(1024)?;
        let mut rewards = Vec::new();
        for _ in 0..n {
            rewards.push((self.id()?.to_string(), self.word()?));
        }
        let n = self.count(128)?;
        let mut requirements = Vec::new();
        for _ in 0..n {
            links.push(self.pos);
            requirements.push(self.requirement()?);
        }
        let id = self.id()?.to_string();
        let desc = self.text(8192)?;
        let _icon = self.text(4096)?;
        let title = self.text(8192)?;
        self.word()?;
        if listed && (desc.is_empty() || title.is_empty()) {
            return None;
        }
        Some(Entry {
            id,
            listed,
            position: None,
            title_key: title.into(),
            description_key: desc.into(),
            experience,
            rewards,
            requirements,
        })
    }
    fn journal(&mut self, budget: &mut usize, links: &mut Vec<usize>) -> Option<Journal> {
        let count = self.count(4096)?;
        if count == 0 || self.data.len().saturating_sub(self.pos) < count * 62 {
            return None;
        }
        let mut records = Vec::new();
        let mut by_id = BTreeMap::new();
        let mut listed = 0;
        for i in 0..count {
            *budget = budget.checked_sub(1)?;
            let row = self.record(links)?;
            if by_id.insert(row.id.to_ascii_lowercase(), i).is_some() {
                return None;
            }
            listed += usize::from(row.listed);
            records.push(row);
        }
        if self.count(count)? != listed {
            return None;
        }
        let mut seen = BTreeSet::new();
        for rank in 1..=listed {
            let key = self.id()?;
            let row = records.get_mut(*by_id.get(&key.to_ascii_lowercase())?)?;
            if row.id != key || !row.listed || !seen.insert(key) {
                return None;
            }
            row.position = Some(rank);
        }
        // All observed journals end with a zero word before other world data.
        if self.word()? != 0 {
            return None;
        }
        Some(Journal { records, listed })
    }
}
pub fn parse(data: &[u8]) -> Result<Journal, &'static str> {
    located(data).map(|(journal, _, _)| journal)
}

/// Only the unique complete journal can supply relocation sites. A candidate
/// that fails after one or more requirements must lose all of its links.
pub(crate) fn located(
    data: &[u8],
) -> Result<(Journal, std::ops::Range<usize>, Vec<usize>), &'static str> {
    let mut head = Reader { data, pos: 0 };
    if !head.word().is_some_and(|m| MAGICS.contains(&m)) || !matches!(head.word(), Some(1 | 2)) {
        return Err("此存档文件头或世界版本暂不支持任务核对");
    }
    let mut found = None;
    let mut budget = 250_000usize;
    for (at, _) in data.iter().enumerate().skip(8).filter(|(_, n)| **n == 0x7f) {
        if data[at - 3..at] != [255, 255, 255] {
            continue;
        }
        let mut r = Reader { data, pos: at + 1 };
        let mut links = Vec::new();
        let result = r.journal(&mut budget, &mut links);
        if budget == 0 {
            return Err("任务表候选数量异常，无法核对");
        }
        if let Some(journal) = result {
            if found.is_some() {
                return Err("多份任务表均能通过校验，无法确定来源");
            }
            found = Some((journal, at + 1..r.pos, links));
        }
    }
    found.ok_or("未发现任务记录与任务栏名单一致的完整任务表")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tunnel_pairs_keep_zero_but_reject_overlong_or_truncated_coordinates() {
        assert_eq!(Tunnel::decode(&[]).unwrap().unique, 0);
        assert_eq!(Tunnel::decode(&[0; 16]).unwrap().unique, 1);
        assert!(Tunnel::decode(&[0; 15]).is_err());
        assert!(Tunnel::decode(&vec![0; 200_001 * 8]).is_err());
    }
    fn word(b: &mut Vec<u8>, n: u32) {
        b.extend(n.to_le_bytes())
    }
    fn string(b: &mut Vec<u8>, s: &str) {
        word(b, s.len() as u32 + 1);
        b.extend(s.as_bytes());
        b.push(0);
    }
    fn add(b: &mut Vec<u8>, names: &[&str]) -> usize {
        word(b, 0x7fffffff);
        word(b, 2);
        let mut marker = 0;
        for (i, k) in ["first", "second"].iter().enumerate() {
            let mut head = [0; 25];
            head[9] = u8::from(i == 1);
            head[13] = head[9];
            b.extend(head);
            word(b, 10);
            word(b, 1);
            string(b, "money");
            word(b, 30);
            word(b, 1);
            marker = b.len();
            word(b, marker as u32 + 24);
            b.extend([0x11, 0x89, 0x99, 0x7c]);
            word(b, 1);
            word(b, 35850);
            word(b, 3);
            word(b, 10);
            string(b, k);
            for label in ["%desc", "texture", "%title"] {
                string(b, if i == 0 { "" } else { label })
            }
            word(b, 0);
        }
        word(b, names.len() as u32);
        for id in names {
            string(b, id)
        }
        word(b, 0);
        marker
    }
    fn sample() -> Vec<u8> {
        let mut b = MAGICS[0].to_le_bytes().to_vec();
        word(&mut b, 1);
        b
    }
    #[test]
    fn journal_membership_independent_of_order_and_technology_text() {
        let mut data = sample();
        string(&mut data, "second");
        string(&mut data, "first");
        add(&mut data, &["second"]);
        let j = parse(&data).unwrap();
        assert_eq!(j.listed, 1);
        assert_eq!(j.records[0].position, None);
        assert_eq!(j.records[1].position, Some(1));
        assert_eq!(j.records[1].rewards, vec![("money".into(), 30)]);
        let test = &j.records[1].requirements[0];
        assert_eq!(test.current, Some(3));
        assert_eq!(test.goal, Some(10));
        assert_eq!(test.kind, "kill");
        assert_eq!(test.targets, vec![35850]);
        data[..4].copy_from_slice(&MAGICS[1].to_le_bytes());
        data[4] = 2;
        assert_eq!(parse(&data).unwrap(), j);
        data[4] = 3;
        assert!(parse(&data).is_err());
    }
    #[test]
    fn missing_duplicate_conflicting_names_and_broken_lengths_fail_closed() {
        for ids in [
            &[][..],
            &["missing"][..],
            &["first"][..],
            &["second", "second"][..],
        ] {
            let mut b = sample();
            add(&mut b, ids);
            assert!(parse(&b).is_err());
        }
        let mut b = sample();
        let marker = add(&mut b, &["second"]);
        for len in 0..b.len() {
            assert!(parse(&b[..len]).is_err())
        }
        for wrong in [0, u32::MAX, marker as u32, marker as u32 + 16] {
            let mut x = b.clone();
            x[marker..marker + 4].copy_from_slice(&wrong.to_le_bytes());
            assert!(parse(&x).is_err());
        }
        add(&mut b, &["second"]);
        assert!(parse(&b).unwrap_err().contains("多份"));
    }
    #[test]
    fn coordinates_never_become_contiguous_progress_or_technology_counts() {
        for (tag, kind) in [
            ([0xae, 0xea, 0x4b, 0x47], "dig_tunnel"),
            ([1, 0x6d, 0x5b, 0xab], "technology"),
            ([9; 4], "unknown"),
        ] {
            let mut b = Vec::new();
            word(&mut b, 48);
            b.extend(tag);
            word(&mut b, 4);
            b.extend([0u8; 32]);
            word(&mut b, 3);
            let mut r = Reader { data: &b, pos: 0 };
            let value = r.requirement().unwrap();
            assert_eq!(value.current, None);
            assert_eq!(value.kind, kind);
            if kind == "dig_tunnel" {
                assert_eq!(value.goal, Some(3));
                assert_eq!(value.points, Some(4))
            } else {
                assert_eq!(value.goal, None)
            }
        }
    }
    #[test]
    fn research_pair_requires_exact_shape_and_range() {
        for (fields, expected) in [
            (vec![5, 0], Some([5, 0])),
            (vec![511, 63], Some([511, 63])),
            (vec![0, 0], Some([0, 0])),
            (vec![512, 1], None),
            (vec![5, 64], None),
            (vec![1, 1, 1], None),
            (vec![0], None),
        ] {
            let mut b = Vec::new();
            word(&mut b, (8 + fields.len() * 4) as u32);
            b.extend([1, 0x6d, 0x5b, 0xab]);
            for n in fields {
                word(&mut b, n);
            }
            let r = Reader { data: &b, pos: 0 }.requirement().unwrap();
            assert_eq!(r.research, expected);
            assert_eq!((r.current, r.goal), (None, None));
        }
    }
    #[test]
    fn axis_runs_and_distinct_points_do_not_count_duplicates_or_diagonals() {
        let mut raw = Vec::new();
        for (x, y) in [
            (7, 3),
            (8, 3),
            (7, 3),
            (9, 3),
            (9, 4),
            (10, 5),
            (u32::MAX, 5),
        ] {
            word(&mut raw, x);
            word(&mut raw, y);
        }
        let a = Tunnel::from_bytes(&raw);
        assert_eq!((a.unique, a.horizontal, a.vertical), (6, 3, 2));
        assert_eq!(a.first_points.len(), 6);
        assert_eq!(a.digest.len(), 64);
        raw[0] = 9;
        let b = Tunnel::from_bytes(&raw);
        assert_ne!(a.digest, b.digest);
        for i in 0..30 {
            word(&mut raw, i);
            word(&mut raw, 12);
        }
        let c = Tunnel::from_bytes(&raw);
        assert_eq!((c.horizontal, c.first_points.len()), (30, 12));
        let d = Tunnel::from_bytes(&[]);
        assert_eq!((d.horizontal, d.vertical, d.unique), (0, 0, 0));
    }
    #[test]
    fn local_journals_if_requested() {
        let Ok(paths) = std::env::var("CTW_QUEST_SAVE_FILES") else {
            return;
        };
        let mut counts = [0; 5];
        for path in paths.split('|') {
            let data = std::fs::read(path).unwrap();
            let journal =
                parse(&data).unwrap_or_else(|error| panic!("file {}: {error}", counts[0]));
            counts[0] += 1;
            counts[1] += journal.records.len();
            counts[2] += journal.listed;
            for e in journal.records {
                assert_eq!(e.listed, e.position.is_some());
                for r in e.requirements {
                    counts[3] += usize::from(r.kind == "technology");
                    counts[4] += usize::from(r.kind == "unknown");
                }
            }
        }
        eprintln!(
            "local journals: files={} records={} listed={} tech={} unknown={}",
            counts[0], counts[1], counts[2], counts[3], counts[4]
        );
        assert!(counts[0] > 0);
    }
}
