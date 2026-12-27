//! Atomic file replacement with a durable intent between the last verified
//! cursor and the next one. Reopening never commits an incomplete operation.
use super::*;

pub(super) fn image(index: usize) -> String {
    format!("{index:02}.bin")
}
const INTERRUPTED: &str = "操作中断，请重新打开测试槽并恢复上一步";
const CHANGED: &str = "工作槽文件出现清单外变化，已停止，未覆盖未知内容";

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Cursor {
    revision: String,
    sequence: u64,
    pub(super) step: usize,
    through: usize,
    pub(super) pending: Option<usize>,
    stamp: String,
}
impl Cursor {
    pub(super) fn start(revision: &str) -> Result<Self> {
        Self::new(revision, 0, 0, 0, None)
    }
    fn new(
        revision: &str,
        sequence: u64,
        step: usize,
        through: usize,
        pending: Option<usize>,
    ) -> Result<Self> {
        let stamp = digest(&encode(&(
            FORMAT, revision, sequence, step, through, pending,
        ))?);
        Ok(Self {
            revision: revision.into(),
            sequence,
            step,
            through,
            pending,
            stamp,
        })
    }
    fn advanced(&self, step: usize, pending: Option<usize>) -> Result<Self> {
        Self::new(
            &self.revision,
            self.sequence
                .checked_add(1)
                .filter(|v| *v < 9_007_199_254_740_991)
                .ok_or(BAD)?,
            step,
            self.through.max(step),
            pending,
        )
    }
    fn read(dir: &Path, key: &str, n: usize) -> Result<Self> {
        let data = copy_output::read_limited(dir, Path::new(STATE), 2048)?;
        let c: Self = serde_json::from_slice(&data).map_err(|_| BAD)?;
        if c.step > c.through
            || c.through > n
            || c.pending.is_some_and(|p| p > n || p == c.step)
            || c.sequence >= 9_007_199_254_740_991
            || c != Self::new(key, c.sequence, c.step, c.through, c.pending)?
        {
            return Err(BAD.into());
        }
        Ok(c)
    }
}

pub(super) fn allowed(folder: &Path, excluded: &[PathBuf]) -> Result<()> {
    plain(folder, true)?;
    let dir = folder.canonicalize().map_err(io)?;
    for p in excluded {
        let root = match p.canonicalize() {
            Ok(root) => root,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(io(e)),
        };
        if dir.starts_with(root) {
            return Err("测试槽不能位于存档、游戏或备份目录".into());
        }
    }
    Ok(())
}

fn header(dir: &Path, id: &str) -> Result<(Manifest, String)> {
    if !id_ok(id) {
        return Err(BAD.into());
    }
    plain(dir, true)?;
    let bytes = copy_output::read_limited(dir, Path::new(META), LIMIT)?;
    let key = digest(&bytes);
    if !key.starts_with(&id[6..]) {
        return Err(BAD.into());
    }
    let m: Manifest = serde_json::from_slice(&bytes).map_err(|_| BAD)?;
    m.validate()?;
    Ok((m, key))
}

pub(super) fn list(root: &Path) -> Result<Value> {
    let mut rows = vec![];
    let mut skipped = 0;
    if root.try_exists().map_err(io)? {
        plain(root, true)?;
        for child in fs::read_dir(root).map_err(io)? {
            let child = child.map_err(io)?;
            let Some(id) = child
                .file_name()
                .to_str()
                .filter(|v| id_ok(v))
                .map(str::to_owned)
            else {
                continue;
            };
            let Ok((meta, key)) = header(&child.path(), &id) else {
                skipped += 1;
                continue;
            };
            let Ok(c) = Cursor::read(&child.path(), &key, meta.steps.len()) else {
                skipped += 1;
                continue;
            };
            let mut row = meta.overview(&id);
            row["step"] = json!(c.step);
            row["interrupted"] = json!(c.pending.is_some());
            rows.push(row);
        }
        rows.sort_by_key(|r| std::cmp::Reverse(r["created_ms"].as_u64()));
    }
    Ok(json!({"ok":true,"read_only":true,"isolated":true,"rows":rows,"skipped":skipped}))
}

pub(super) fn open(root: &Path, id: &str) -> Result<Session> {
    if !id_ok(id) {
        return Err(BAD.into());
    }
    plain(root, true)?;
    Session::load(&root.join(id), id)
}

// All temporaries are outside the verified directory but on the same
// filesystem. A process exit cannot leave an extra file inside a slot.
fn replace(dir: &Path, path: &Path, data: &[u8], before: &[u8]) -> Result<()> {
    let parent = dir.parent().ok_or(BAD)?;
    let mut staged = tempfile::Builder::new()
        .prefix(".pending-")
        .tempfile_in(parent)
        .map_err(io)?;
    staged
        .write_all(data)
        .and_then(|_| staged.as_file().sync_all())
        .map_err(io)?;
    if fs::read(staged.path()).map_err(io)? != data {
        return Err("测试槽暂存数据回读不一致".into());
    }
    plain(parent, true)?;
    plain(dir, true)?;
    let relative = path.strip_prefix(dir).map_err(|_| BAD)?;
    for part in relative.ancestors().skip(1) {
        plain(&dir.join(part), true)?;
    }
    if copy_output::read_limited(dir, relative, before.len())? != before {
        return Err(CHANGED.into());
    }
    staged.persist(path).map_err(|e| io(e.error))?;
    if copy_output::read_limited(dir, relative, data.len())? != data {
        return Err(INTERRUPTED.into());
    }
    Ok(())
}

pub(super) struct Session {
    dir: PathBuf,
    id: String,
    pub(super) meta: Manifest,
    pub(super) cursor: Cursor,
    actual: usize,
    _guard: fs::File,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Action {
    Next,
    Apply,
    Undo,
    Redo,
    Restore,
    Recover,
}

impl Session {
    pub(super) fn check_stamp(&self, stamp: &str) -> Result<()> {
        if self.cursor.pending.is_some() || self.cursor.stamp != stamp {
            return Err(OLD.into());
        }
        Ok(())
    }

    pub(super) fn load(dir: &Path, id: &str) -> Result<Self> {
        plain(dir, true)?;
        let marker = dir.join(LOCK);
        if copy_output::read_limited(dir, Path::new(LOCK), 64)? != FORMAT.as_bytes() {
            return Err(BAD.into());
        }
        let guard = fs::File::open(marker).map_err(io)?;
        guard
            .try_lock()
            .map_err(|_| "另一窗口正在操作这个测试槽，请稍后重新打开")?;
        let (meta, key) = header(dir, id)?;
        let cursor = Cursor::read(dir, &key, meta.steps.len())?;
        let mut session = Self {
            dir: dir.into(),
            id: id.into(),
            meta,
            cursor,
            actual: 0,
            _guard: guard,
        };
        session.actual = session.verify()?;
        Ok(session)
    }
    fn world(&self, area: &str) -> PathBuf {
        Path::new(area).join(&self.meta.slot).join(&self.meta.file)
    }
    fn target(&self, area: &str) -> PathBuf {
        if self.meta.layout.is_some() {
            Path::new(area).join(layout::FILE)
        } else {
            self.world(area)
        }
    }
    fn layout(&self) -> Result<(Vec<u8>, layout::Layout)> {
        let raw = copy_output::read_limited(&self.dir, &self.world(BACKUP), MAX_FILE)?;
        let layout = layout::Layout::replay(&raw, &self.meta)?;
        if self.bytes(0)? != layout.before || self.bytes(1)? != layout.after {
            return Err(BAD.into());
        }
        Ok((raw, layout))
    }
    pub(super) fn check_placement(&self, stamp: &str) -> Result<()> {
        if self.meta.layout.is_none() || self.cursor.pending.is_some() || self.cursor.stamp != stamp
        {
            return Err(OLD.into());
        }
        if self.actual != 1 || self.verify()? != self.actual {
            return Err("请先应用到布局，再核对独立世界副本".into());
        }
        Ok(())
    }
    pub(super) fn placement_input(&self, stamp: &str) -> Result<(Vec<u8>, layout::Layout)> {
        self.check_placement(stamp)?;
        self.layout()
    }
    pub(super) fn bytes(&self, index: usize) -> Result<Vec<u8>> {
        let (expected, size) = self.meta.expected(index)?;
        let file = if index == 0 {
            self.target(BACKUP)
        } else {
            Path::new(IMAGES).join(image(index))
        };
        let bytes = copy_output::read_limited(&self.dir, &file, size)?;
        if bytes.len() != size || digest(&bytes) != expected {
            return Err(BAD.into());
        }
        Ok(bytes)
    }
    fn tree(&self) -> Result<()> {
        let mut paths = vec![PathBuf::from(STATE), PathBuf::from(LOCK)];
        if let Some(pair) = &self.meta.evidence {
            paths.extend(pair.paths());
        }
        paths.extend((1..=self.meta.steps.len()).map(|i| Path::new(IMAGES).join(image(i))));
        for part in [BACKUP, WORK] {
            let root = Path::new(part).join(&self.meta.slot);
            paths.extend(self.meta.files.iter().map(|e| root.join(&e.name)));
            if self.meta.layout.is_some() {
                paths.push(self.target(part));
            }
        }
        copy_output::check_tree(&self.dir, META, &paths)
    }
    fn verify(&self) -> Result<usize> {
        self.tree()?;
        if let Some(pair) = &self.meta.evidence {
            pair.load(&self.dir)?;
        }
        let key = &self.cursor.revision;
        if digest(&copy_output::read_limited(
            &self.dir,
            Path::new(META),
            LIMIT,
        )?) != *key
            || Cursor::read(&self.dir, key, self.meta.steps.len())? != self.cursor
        {
            return Err(OLD.into());
        }
        let mut actual = None;
        for e in self.meta.files.iter().chain(&self.meta.layout) {
            let path = if e.name == layout::FILE {
                PathBuf::from(layout::FILE)
            } else {
                Path::new(&self.meta.slot).join(&e.name)
            };
            let base =
                copy_output::read_limited(&self.dir, &Path::new(BACKUP).join(&path), e.size)?;
            if base.len() != e.size || digest(&base) != e.sha256 {
                return Err(format!("备份 {} 与清单不一致，已停止", e.name));
            }
            let work =
                copy_output::read_limited(&self.dir, &Path::new(WORK).join(&path), MAX_FILE)?;
            if e.name != self.meta.base()?.name {
                if work != base {
                    return Err(format!("工作槽的 {} 已变化，未写入", e.name));
                }
                continue;
            }
            let h = digest(&work);
            for idx in std::iter::once(self.cursor.step).chain(self.cursor.pending) {
                let (hash, len) = self.meta.expected(idx)?;
                if h == hash && len == work.len() {
                    if (idx == 0 && work != base) || (idx != 0 && self.bytes(idx)? != work) {
                        return Err(CHANGED.into());
                    }
                    actual = Some(idx);
                    break;
                }
            }
        }
        actual.ok_or_else(|| CHANGED.into())
    }
    pub(super) fn report(&self) -> Result<Value> {
        let mut v = self.meta.overview(&self.id);
        let (hash, size) = self.meta.expected(self.actual)?;
        let fields = json!({"ok":true,"read_only":true,"isolated":true,"loaded_in_game":false,
            "step":self.cursor.step,"through":self.cursor.through,"actual":self.actual,"pending":self.cursor.pending,
            "sequence":self.cursor.sequence,"stamp":self.cursor.stamp,"steps":self.meta.steps,
            "files":self.meta.files,"sha256":hash,"size":size,
            "unchanged":self.meta.files.len()-usize::from(self.meta.layout.is_none()),
            "layout_path":self.meta.layout.as_ref().map(|_|self.dir.join(self.target(WORK))),
            "working":self.dir.join(WORK).join(&self.meta.slot),"backup":self.dir.join(BACKUP).join(&self.meta.slot)});
        v.as_object_mut()
            .unwrap()
            .extend(fields.as_object().unwrap().clone());
        Ok(v)
    }
    fn rebuild(&self, raw: &[u8], index: usize) -> Result<(Review, Provenance)> {
        if self.meta.project.get("added_room").is_some() {
            let pair = self
                .meta
                .evidence
                .as_ref()
                .ok_or("旧测试槽未保留较早存档。请从原来的双来源副本重新建槽，仍可撤销或还原。")?
                .load(&self.dir)?;
            let doc = serde_json::from_slice(&pair.manifest).map_err(|_| BAD)?;
            let review = Archive::added_review(&self.meta.file, &doc, raw, &pair.earlier)?;
            if index != 1 || review.project != self.meta.project {
                return Err(BAD.into());
            }
            return Ok((review, Provenance::Added(pair)));
        }
        let source = Source::retained(&self.meta.file, &digest(raw));
        let plan = prefixes(self.meta.plan()?).swap_remove(index - 1).1;
        let review = Review::build(&source, raw, plan)?;
        if index == self.meta.steps.len() && review.project != self.meta.project {
            return Err(BAD.into());
        }
        Ok((review, Provenance::Project))
    }
    fn verified_prefix(&self) -> Result<Archive> {
        let original = self.bytes(0)?;
        let index = if self.actual == 0 {
            self.meta.steps.len()
        } else {
            self.actual
        };
        let (review, provenance) = self.rebuild(&original, index)?;
        if review.bytes != self.bytes(index)? {
            return Err(CHANGED.into());
        }
        Ok(Archive {
            folder: self.dir.clone(),
            original,
            review,
            provenance,
            whole: None,
        })
    }
    pub(super) fn export(&self, stamp: &str, output: &Path, excluded: &[PathBuf]) -> Result<Value> {
        self.check_stamp(stamp)?;
        if self.meta.layout.is_some() {
            return Err("复制布局没有改动世界文件，不能另存为已应用的整槽".into());
        }
        if self.actual == 0 {
            return Err("请先应用至少一步，再另存整槽".into());
        }
        let archive = self.verified_prefix()?;
        let files = read_slot(
            &self.dir.join(BACKUP).join(&self.meta.slot),
            &self.meta.file,
            &archive.original,
            archive.review.bytes.len(),
        )?;
        let record = super::super::Record::create(&self.meta.slot, &files, &archive)?;
        if record.files != self.meta.files || self.verify()? != self.actual {
            return Err(OLD.into());
        }
        let stage = copy_output::stage(excluded, output, ".slot-project-")?;
        let mut receipt = record.stage_pair(&archive, files, Some(stage.path()))?;
        if self.verify()? != self.actual {
            return Err(OLD.into());
        }
        receipt["id"] = json!(&self.id);
        receipt["stamp"] = json!(stamp);
        receipt["step"] = json!(self.actual);
        receipt["isolated"] = json!(true);
        receipt["earlier"] = json!(record.earlier);
        receipt["path"] = json!(copy_output::finish(stage, output, "slot-project")?);
        Ok(receipt)
    }
    /// Compare the actual work file with the independently rebuilt prefix.
    /// At step zero show the proposed full change against the untouched backup.
    pub(super) fn inspect(&self, stamp: &str) -> Result<Value> {
        self.inspect_with(stamp, None)
    }
    pub(super) fn inspect_with(&self, stamp: &str, file: Option<&[u8]>) -> Result<Value> {
        self.check_stamp(stamp)?;
        if self.meta.layout.is_some() {
            let (_, layout) = self.layout()?;
            let observation = file.map(|bytes| layout.compare(bytes)).transpose()?;
            if self.verify()? != self.actual {
                return Err(OLD.into());
            }
            return Ok(
                json!({"ok":true,"isolated":true,"read_only":true,"id":self.id,
                "step":self.actual,"stamp":stamp,"layout":layout.details,"observation":observation,
                "source_sha256":self.meta.original()?.sha256,
                "revision":self.meta.project["revision"],"sha256":self.meta.expected(self.actual)?.0}),
            );
        }
        let archive = self.verified_prefix()?;
        let review = &archive.review;
        let work = copy_output::read_limited(&self.dir, &self.world(WORK), MAX_FILE)?;
        if work != self.bytes(self.actual)? {
            return Err(CHANGED.into());
        }
        let result = crate::save_project::follow_up::compare(
            &archive.original,
            review,
            file.unwrap_or(&work),
        )?;
        if self.verify()? != self.actual {
            return Err(OLD.into());
        }
        Ok(
            json!({"ok":true,"read_only":true,"isolated":true,"id":self.id,"stamp":stamp,
            "step":self.actual,"preview":review.info(),"report":result}),
        )
    }
    fn save(&mut self, next: Cursor) -> Result<()> {
        replace(
            &self.dir,
            &self.dir.join(STATE),
            &encode(&next)?,
            &encode(&self.cursor)?,
        )?;
        self.cursor = next;
        Ok(())
    }
    fn switch(&mut self, to: usize, data: &[u8]) -> Result<()> {
        if self.actual != to {
            let bytes = self.bytes(self.actual)?;
            replace(&self.dir, &self.dir.join(self.target(WORK)), data, &bytes)?;
        }
        self.actual = self.verify()?;
        if self.actual != to {
            return Err(INTERRUPTED.into());
        }
        Ok(())
    }
    fn recover(&mut self) -> Result<()> {
        if self.cursor.pending.is_none() {
            return Err(OLD.into());
        }
        self.actual = self.verify()?;
        let previous = self.cursor.step;
        self.switch(previous, &self.bytes(previous)?)?;
        self.save(self.cursor.advanced(previous, None)?)
    }
    pub(super) fn change(
        &mut self,
        stamp: &str,
        action: Action,
        mut check: impl FnMut(&str) -> Result<()>,
    ) -> Result<()> {
        if self.cursor.stamp != stamp {
            return Err(OLD.into());
        }
        if action == Action::Recover {
            return self.recover();
        }
        if self.cursor.pending.is_some() {
            return Err(INTERRUPTED.into());
        }
        let current = self.cursor.step;
        let count = self.meta.steps.len();
        let to = match action {
            Action::Next if current == self.cursor.through && current < count => current + 1,
            Action::Redo if current < self.cursor.through => current + 1,
            Action::Undo if current > 0 => current - 1,
            Action::Apply if current < count => count,
            Action::Restore if current > 0 => 0,
            _ => return Err("没有可执行的步骤".into()),
        };
        let data = self.bytes(to)?;
        // Apply may skip several images. Make sure every intermediate undo
        // destination is intact before advancing the durable cursor. A broken
        // future image must never prevent a direct restore to the backup.
        if to > current {
            for i in 1..to {
                if i != current {
                    self.bytes(i)
                        .map_err(|e| format!("第 {i} 步的撤销文件无法核对，未应用 · {e}"))?;
                }
            }
        }
        // Forward operations rerun the native plan. Undo and recovery do not
        // depend on having the game installation or an active save available.
        if to > current && self.meta.layout.is_some() {
            if self.layout()?.1.after != data {
                return Err(BAD.into());
            }
        } else if to > current {
            let raw = self.bytes(0)?;
            let plan = prefixes(self.meta.plan()?).swap_remove(to - 1).1;
            basics::check_cycle(&plan.basics)?;
            if self.rebuild(&raw, to)?.0.bytes != data {
                return Err(BAD.into());
            }
        }
        if self.verify()? != current {
            return Err(OLD.into());
        }
        self.save(self.cursor.advanced(current, Some(to))?)?;
        let result = (|| {
            check("before")?;
            self.switch(to, &data)?;
            check("after")?;
            self.save(self.cursor.advanced(to, None)?)
        })();
        match result {
            Ok(()) => Ok(()),
            Err(e) => match self.recover() {
                Ok(()) => Err(format!("{e}，已恢复到第 {current} 步，请重新打开核对")),
                Err(why) => Err(format!("{e} · {why} · {INTERRUPTED}")),
            },
        }
    }
}
