//! Versioned, per-world placement receipts in the tool's private data folder.
//! Nothing here is a saved write instruction: the running world must be
//! matched and its affected words and registered items independently checked.
use super::{
    history::{Placed, FIRST, MAX_RECEIPTS},
    *,
};
use crate::save_snapshots::{digest, plain};
use serde::Deserialize;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

mod world;
pub(in crate::structure_sites) use world::Scope;
use world::{landmark, Landmark, Witness};

const VERSION: u32 = 1;
const MAX_BYTES: u64 = 64 * 1024 * 1024;
const INVALID: &str = "结构记录不完整或校验失败，原文件已保留";
const STALE: &str = "结构记录已被其他窗口更新，请重新扫描";
type Materials = BTreeMap<u16, String>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Document {
    checksum: String,
    body: Book,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Book {
    version: u32,
    scope: Scope,
    witness: Witness,
    next: u32,
    // Numeric keys are stored in an ordered list, so duplicates cannot be
    // silently overwritten while reading a damaged JSON object.
    records: Vec<(u32, Saved)>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    file: String,
    name: String,
    variant: usize,
    bounds: Bounds,
    overlaps: Vec<Landmark>,
    materials: BTreeMap<u16, String>,
    // [column, row, original front/inner, generated front/inner, retired mask].
    // The unchanged side is context, never a target.
    cells: Vec<[u16; 7]>,
    objects: Vec<Anchor>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anchor {
    id: String,
    serial: u32,
    col: usize,
    row: usize,
    position: [u64; 4],
    retired: bool,
}

fn materials(changes: &[Stamp], names: &Materials) -> Result<Materials> {
    let mut used = Materials::new();
    for t in changes {
        for side in 0..2 {
            if t.before[side] == t.after[side] {
                continue;
            }
            for n in [t.before[side], t.after[side]] {
                if n == EMPTY {
                    continue;
                }
                if !used.contains_key(&n) {
                    let name = names
                        .get(&n)
                        .filter(|s| !s.is_empty() && s.len() <= 256)
                        .ok_or_else(|| format!("无法核对结构的材质 #{n}"))?;
                    used.insert(n, name.to_ascii_lowercase());
                }
            }
        }
    }
    Ok(used)
}

impl Saved {
    fn cells(p: &Placed) -> impl Iterator<Item = [u16; 7]> + '_ {
        p.changes.iter().zip(&p.protected).map(|(t, &skip)| {
            [
                t.col as u16,
                t.row as u16,
                t.before[0],
                t.before[1],
                t.after[0],
                t.after[1],
                skip as u16,
            ]
        })
    }

    fn capture(p: &Placed, names: &Materials) -> Result<Self> {
        let cells = Self::cells(p).collect();
        let objects = p
            .objects
            .iter()
            .map(|o| Anchor {
                id: o.id.clone(),
                serial: o.serial,
                col: o.col,
                row: o.row,
                position: o.position,
                retired: !o.registered,
            })
            .collect();
        Ok(Self {
            file: p.file.clone(),
            name: p.name.clone(),
            variant: p.variant,
            bounds: p.bounds,
            overlaps: p.overlaps.iter().map(landmark).collect(),
            cells,
            objects,
            materials: materials(&p.changes, names)?,
        })
    }

    fn restore(self, f: &Frame, names: &Materials) -> Result<Placed> {
        let b = self.bounds;
        if b.width == 0
            || b.height == 0
            || b.col.checked_add(b.width).is_none_or(|n| n > f.width)
            || b.row
                .checked_add(b.height)
                .is_none_or(|n| n > f.tiles.len() / f.width)
            || self.cells.len() > attachments::saved_capacity(&self.file, self.variant, b.shape())
            || self.objects.len() > 128
            || (self.cells.is_empty() && self.objects.is_empty())
            || self.overlaps.len() > 4096
            || self.file.len() > 260
            || self.name.len() > 512
            || self.name.trim().is_empty()
            || self.file.contains(['/', '\\', ':', '\0'])
            || !self.file.to_ascii_lowercase().ends_with(".map")
            || self.variant == 0
        {
            return Err(INVALID.into());
        }
        let mut changes = Vec::new();
        let mut protected = Vec::new();
        let mut coords = BTreeSet::new();
        for [x, y, a, bg, c, d, skip] in self.cells {
            let changed = u16::from(a != c) + 2 * u16::from(bg != d);
            if changed == 0
                || skip & !changed != 0
                || !b.contains(x as usize, y as usize)
                || !coords.insert((x, y))
                || [a, bg, c, d].into_iter().any(|v| v >= 16384 && v != EMPTY)
                || a != c && c == EMPTY
                || bg != d && d == EMPTY
            {
                return Err(INVALID.into());
            }
            changes.push(Stamp {
                col: x.into(),
                row: y.into(),
                before: [a, bg],
                after: [c, d],
            });
            protected.push(skip as u8);
        }
        if materials(&changes, names)? != self.materials {
            return Err("结构记录中的材质表与本局不同，未载入该记录".into());
        }
        let mut objects = Vec::new();
        let mut serials = BTreeSet::new();
        let mut anchors = BTreeMap::<(usize, usize), Vec<String>>::new();
        for a in self.objects {
            if !b.contains(a.col, a.row)
                || a.serial == 0
                || !serials.insert(a.serial)
                || !(attachments::allowed(
                    &self.file,
                    self.variant,
                    b.shape(),
                    &a.id,
                    a.col - b.col,
                    a.row - b.row,
                ) || whole::archive_optional(
                    &self.file,
                    self.variant,
                    b.shape(),
                    &a.id,
                    a.col - b.col,
                    a.row - b.row,
                ))
                || a.position.iter().any(|&v| !f64::from_bits(v).is_finite())
            {
                return Err(INVALID.into());
            }
            let peers = anchors.entry((a.col, a.row)).or_default();
            if peers.len() > 1
                || peers
                    .first()
                    .is_some_and(|id| !attachments::paired(&self.file, id, &a.id))
            {
                return Err(INVALID.into());
            }
            peers.push(a.id.clone());
            // No address or vtable is ever deserialized. Only one registered
            // instance of the original serial at the original anchor can bind.
            let mut found = f.objects.iter().filter(|o| o.serial == a.serial);
            let matched = found.next().filter(|o| {
                !a.retired
                    && o.registered
                    && o.addr != 0
                    && o.col == a.col
                    && o.row == a.row
                    && o.id == a.id
                    && o.position == a.position
                    && found.next().is_none()
                    && f.objects.iter().filter(|v| v.addr == o.addr).count() == 1
            });
            objects.push(matched.cloned().unwrap_or(Object {
                col: a.col,
                row: a.row,
                id: a.id,
                serial: a.serial,
                addr: 0,
                class: String::new(),
                position: a.position,
                // A missing, previously active object is retired permanently by observe().
                registered: !a.retired,
            }));
        }
        let overlaps = f
            .registrations
            .iter()
            .filter(|r| r.bounds.intersects(b) && self.overlaps.contains(&landmark(r)))
            .cloned()
            .collect();
        Ok(Placed {
            name: self.name,
            file: self.file,
            variant: self.variant,
            bounds: b,
            changes,
            protected,
            overlaps,
            objects,
        })
    }
}

fn document(path: &Path) -> Result<(Book, String)> {
    plain(path, false)?;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    if !(1..=MAX_BYTES).contains(&size) {
        return Err(INVALID.into());
    }
    let mut bytes = Vec::with_capacity(size as usize);
    file.take(size + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 != size {
        return Err(INVALID.into());
    }
    let doc: Document = serde_json::from_slice(&bytes).map_err(|_| INVALID)?;
    if doc.body.version != VERSION
        || hash(&doc.body)? != doc.checksum
        || doc.body.records.len() > MAX_RECEIPTS
        || doc.body.next < FIRST
    {
        return Err(INVALID.into());
    }
    Ok((doc.body, digest(&bytes)))
}

pub(super) struct Store {
    pub(super) scope: Scope,
    path: PathBuf,
    witness: Witness,
    names: Materials,
    revision: Option<String>,
}
pub(in crate::structure_sites) fn root() -> Result<PathBuf> {
    crate::config_path()
        .and_then(|p| p.parent().map(|p| p.join("structure-placements-v1")))
        .ok_or_else(|| "未找到本地结构记录目录".into())
}

impl Store {
    // A new campaign in an old slot has its own witness and file. An
    // ambiguous or damaged archive must never be silently replaced.
    pub(super) fn open(
        root: &Path,
        scope: Scope,
        f: &Frame,
        names: Materials,
    ) -> Result<(Self, BTreeMap<u32, Placed>, u32)> {
        let folder = scope.folder(root)?;
        let mut found = None;
        if folder.try_exists().map_err(|e| e.to_string())? {
            plain(root, true)?;
            plain(&folder, true)?;
            for entry in fs::read_dir(&folder).map_err(|e| e.to_string())? {
                let path = entry.map_err(|e| e.to_string())?.path();
                if path.extension().and_then(|s| s.to_str()) != Some("json") {
                    continue;
                }
                let (book, etag) = document(&path)?;
                if book.scope != scope
                    || path.file_stem().and_then(|s| s.to_str()) != Some(&hash(&book.witness)?)
                {
                    return Err(INVALID.into());
                }
                let edits = book
                    .records
                    .iter()
                    .rev()
                    .flat_map(|(_, p)| p.cells.iter().copied());
                if !book.witness.matches(f, edits) {
                    continue;
                }
                if found.is_some() {
                    return Err("有多份结构记录与本局相符，已保留全部记录".into());
                }
                found = Some((path, book, etag));
            }
        }
        if let Some((path, book, etag)) = found {
            let mut entries = BTreeMap::new();
            for (id, record) in book.records {
                if !(FIRST..book.next).contains(&id) || entries.contains_key(&id) {
                    return Err(INVALID.into());
                }
                entries.insert(id, record.restore(f, &names)?);
            }
            Ok((
                Self {
                    scope,
                    path,
                    witness: book.witness,
                    names,
                    revision: Some(etag),
                },
                entries,
                book.next,
            ))
        } else {
            let witness = Witness::capture(f);
            if !witness.matches(f, std::iter::empty()) {
                return Err("本局缺少足够的世界特征，生成记录仅在本次会话保留".into());
            }
            let path = folder.join(format!("{}.json", hash(&witness)?));
            if path.try_exists().map_err(|e| e.to_string())? {
                return Err(STALE.into());
            }
            Ok((
                Self {
                    scope,
                    path,
                    witness,
                    names,
                    revision: None,
                },
                BTreeMap::new(),
                FIRST,
            ))
        }
    }

    pub(super) fn same_world(&self, f: &Frame, entries: &BTreeMap<u32, Placed>) -> bool {
        self.witness
            .matches(f, entries.values().rev().flat_map(Saved::cells))
    }
    pub(super) fn revision(&self) -> Option<&str> {
        self.revision.as_deref()
    }

    pub(super) fn check(&self) -> Result<()> {
        match &self.revision {
            Some(old)
                if !self.path.try_exists().map_err(|e| e.to_string())?
                    || digest(&crate::save_map::stable_file(&self.path).ok_or(STALE)?) != *old =>
            {
                Err(STALE.into())
            }
            None if self.path.try_exists().map_err(|e| e.to_string())? => Err(STALE.into()),
            _ => Ok(()),
        }
    }

    pub(super) fn save(&mut self, entries: &BTreeMap<u32, Placed>, next: u32) -> Result<()> {
        let dir = self.path.parent().ok_or(INVALID)?;
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        plain(dir.parent().ok_or(INVALID)?, true)?;
        plain(dir, true)?;
        let lock = fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(dir.join("write.lock"))
            .map_err(|e| e.to_string())?;
        lock.try_lock().map_err(|_| "另一个窗口正在保存结构记录")?;
        self.check()?;
        let records = entries
            .iter()
            .map(|(&id, p)| Ok((id, Saved::capture(p, &self.names)?)))
            .collect::<Result<Vec<_>>>()?;
        let body = Book {
            version: VERSION,
            scope: self.scope.clone(),
            witness: self.witness.clone(),
            next,
            records,
        };
        let bytes = serde_json::to_vec(&Document {
            checksum: hash(&body)?,
            body,
        })
        .map_err(|_| INVALID)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err("结构记录超过容量，旧记录未覆盖".into());
        }
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|e| e.to_string())?;
        tmp.write_all(&bytes)
            .and_then(|_| tmp.as_file().sync_all())
            .map_err(|e| e.to_string())?;
        tmp.persist(&self.path).map_err(|e| e.to_string())?;
        self.revision = Some(digest(&bytes));
        self.check()
    }
}
