use super::*;

impl ItemLocks {
    pub(crate) fn stop(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.targets.clear();
        self.source = None;
    }
    pub(super) fn observe(&mut self, source: &Source) {
        if self.source.as_ref().is_some_and(|active| active != source) {
            self.stop();
        }
    }
    // An unrelated mod row can disappear without moving the locked slot.
    // Retire the stale lock set when a fresh scan detects a new catalog.
    // A late read must never cancel locks that started after it was requested.
    pub(crate) fn observe_inventory(&mut self, generation: u64, scan: &crate::ItemScan) {
        if self.generation != generation || self.targets.is_empty() {
            return;
        }
        if let (Some(pid), Some(world), Some(catalog)) =
            (scan.pid, &scan.world_session, &scan.catalog_token)
        {
            self.observe(&Source::new(pid, world.clone(), catalog.clone()));
        }
    }
    pub(super) fn start(&mut self, source: &Source, targets: &[(String, i32)]) -> u64 {
        self.observe(source);
        self.source = Some(source.clone());
        self.generation = self.generation.wrapping_add(1);
        for (name, qty) in targets {
            self.targets.insert(name.to_ascii_lowercase(), *qty);
        }
        self.generation
    }
    pub(super) fn remove(&mut self, source: &Source, name: &str, qty: i32) -> Result<()> {
        let key = name.to_ascii_lowercase();
        if self.source.as_ref() != Some(source) || self.targets.get(&key) != Some(&qty) {
            return Err("锁定世界或目标已改变，请刷新".into());
        }
        self.targets.remove(&key);
        if self.targets.is_empty() {
            self.stop()
        }
        Ok(())
    }
    pub(super) fn tick(
        &mut self,
        generation: u64,
        run: impl FnOnce(&HashMap<String, i32>) -> Result<()>,
    ) -> bool {
        if generation != self.generation || self.targets.is_empty() {
            return false;
        }
        if run(&self.targets).is_err() {
            self.stop();
            return false;
        }
        true
    }
    pub(crate) fn report(&self) -> Value {
        let mut data = json!({"ok":true,"pid":self.pid});
        if let Some(source) = &self.source {
            data = source.reply()
        }
        let mut rows: Vec<_> = self.targets.iter().collect();
        rows.sort_by_key(|(name, _)| *name);
        data["locked"] = Value::Array(
            rows.into_iter()
                .map(|(name, qty)| json!({"name":name,"qty":qty}))
                .collect(),
        );
        data
    }
}

pub(super) fn schedule(mut p: LiveProcess, world: World, items: Vec<Item>, generation: u64) {
    std::thread::spawn(move || {
        let mut index = HashMap::new();
        for row in &items {
            index
                .entry(row.name_en.to_ascii_lowercase())
                .and_modify(|old| *old = None)
                .or_insert(Some(row));
        }
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            let Ok(mut locks) = crate::item_locks().lock() else {
                return;
            };
            if !locks.tick(generation, |targets| {
                let mut rows = Vec::with_capacity(targets.len());
                for (id, after) in targets {
                    let row = index
                        .get(id)
                        .copied()
                        .flatten()
                        .ok_or("锁定物品已缺失或重名")?;
                    rows.push(Target { row, after: *after });
                }
                let plan = Plan {
                    scope: Scope::Selected,
                    rows,
                    skipped: 0,
                    preview: false,
                    lock: vec![],
                    summary: Value::Null,
                };
                execute(&mut p, &world, &items, &plan, true)
            }) {
                return;
            }
        }
    });
}
