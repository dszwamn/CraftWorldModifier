//! A pack's blocks can be loaded in every world while individual creatures
//! are limited to a specific fauna table. Such a table can veto a catalog
//! entry, never authorize a new ID or replace its normal placement checks.
pub(in crate::pets) mod runtime;
use super::catalog::{entry, without_comments, Profile};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::SystemTime,
};

#[derive(Default, Clone)]
struct Table {
    all: bool,
    entries: BTreeMap<String, bool>,
}
type Tables = BTreeMap<String, Table>;

/// Parse direct children only. Overlay packs contribute entries to an
/// existing world (notably templates_8 for ordinary-world fortress guards).
fn tables(raw: &str) -> Option<Tables> {
    let xml = without_comments(raw.trim_start_matches('\u{feff}'))?;
    let doc = roxmltree::Document::parse(&xml).ok()?;
    let mut out = Tables::new();
    for group in doc
        .root_element()
        .children()
        .filter(|n| n.has_tag_name("fauna"))
    {
        for node in group.children().filter(|n| n.is_element()) {
            let t = out.entry(node.tag_name().name().to_owned()).or_default();
            t.all |= node.attribute("enableAll") == Some("true");
            for actor in node.children().filter(|n| n.has_tag_name("creature")) {
                let Some(name) = actor.attribute("name").filter(|name| entry(name).is_some())
                else {
                    continue;
                };
                let on = match actor.attribute("enabled") {
                    Some("true") => true,
                    Some("false") => false,
                    _ => continue,
                };
                t.entries.insert(name.into(), on);
            }
        }
    }
    Some(out)
}

struct Cached {
    when: SystemTime,
    len: u64,
    data: Tables,
}
#[derive(Default)]
struct Cache {
    root: PathBuf,
    files: HashMap<String, Cached>,
}
impl Cache {
    fn add(&mut self, source: &'static str, out: &mut Tables) -> Option<()> {
        // Source is one of the compile-time catalog paths, never save data.
        let key = source.replace("creatures", "templates");
        let path = self.root.join(&key);
        let info = path.symlink_metadata().ok()?;
        if !info.is_file() || info.len() > 2_000_000 {
            return None;
        }
        let (when, len) = (info.modified().ok()?, info.len());
        if !self
            .files
            .get(&key)
            .is_some_and(|c| c.when == when && c.len == len)
        {
            if !path.canonicalize().ok()?.starts_with(&self.root) {
                return None;
            }
            let raw = std::fs::read_to_string(&path).ok()?;
            if raw.len() as u64 != len || path.metadata().ok()?.modified().ok()? != when {
                return None;
            }
            let data = tables(&raw)?;
            self.files.insert(key.clone(), Cached { when, len, data });
        }
        for (name, t) in &self.files.get(&key)?.data {
            let table = out.entry(name.clone()).or_default();
            table.all |= t.all;
            table.entries.extend(t.entries.clone());
        }
        Some(())
    }
}

fn title(key: &str) -> &str {
    match key {
        "normal" | "biome_usual_medium" => "原始森林",
        "snow" => "冰雪",
        "desert" => "沙漠",
        "underground" | "biome_underground" => "地底",
        "biome_beetles" => "甲虫生活的群落",
        "biome1" => "群落",
        "dlc_temples" => "山谷",
        "two_fortress" => "双塔奇兵",
        "lonely_mountain" => "孤山",
        "wonderwood" => "奇妙的森林",
        "primalcraft" => "死火山",
        "insane_wonderwood" => "希望密林（模组）",
        "insane_cold" => "极寒冰洞",
        "insane_desert" => "狂野平原（模组）",
        "all" => "全部生物",
        other => other,
    }
}

#[derive(Default)]
pub(super) struct World {
    pub(super) name: Option<String>,
    pub(super) key: Option<String>,
    entries: Tables,
}
impl World {
    pub(super) fn read(dir: Option<&Path>, hint: Option<String>, sources: &[&'static str]) -> Self {
        static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
        let mut entries = Tables::new();
        if let Some(root) = dir.and_then(|d| d.canonicalize().ok()) {
            if let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(Cache::default())).lock() {
                if cache.root != root {
                    cache.files.clear();
                    cache.root = root;
                }
                for &source in sources {
                    let _ = cache.add(source, &mut entries);
                }
            }
        }
        Self::from_entries(hint, entries)
    }
    fn from_entries(hint: Option<String>, entries: Tables) -> Self {
        let key = hint.filter(|name| entries.contains_key(name));
        Self {
            name: key.as_deref().map(title).map(str::to_owned),
            key,
            entries,
        }
    }
    fn current(&self) -> Option<&Table> {
        self.entries.get(self.key.as_ref()?)
    }
    pub(super) fn includes(&self, id: &str) -> bool {
        self.current()
            .is_some_and(|t| t.entries.get(id).copied().unwrap_or(t.all))
    }
    pub(super) fn reason(&self, p: &Profile, count: usize) -> Option<String> {
        // An actual live individual is stronger than a static template,
        // particularly for user-defined worlds and mod spawn events.
        if count > 0 || self.includes(&p.id) {
            return None;
        }
        let table = self.current()?;
        let name = self.name.as_deref()?;
        let mut alternatives = Vec::new();
        for (world, t) in &self.entries {
            if t.entries.get(&p.id) != Some(&true) {
                continue;
            }
            let display = title(world);
            if !alternatives.contains(&display) {
                alternatives.push(display);
            }
        }
        if alternatives.is_empty() {
            // Some event and mod actors have no entry in any fauna list.
            // Do not infer a world ban solely from an omitted name.
            return table
                .entries
                .contains_key(&p.id)
                .then(|| format!("「{name}」的生物配置已停用此物种。"));
        }
        alternatives.sort_by_key(|s| s.contains("模组"));
        let places = alternatives
            .into_iter()
            .take(4)
            .collect::<Vec<_>>()
            .join("、");
        Some(format!("「{name}」未启用此物种。可在{places}中重新选点。"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_are_per_world_and_an_existing_actor_wins() {
        let xml = r#"<root><fauna>
            <normal><creature name="dwarf_fortress_bow" enabled="true"/>
              <!-- <creature name="ww_lizard_worker" enabled="true"/> --></normal>
            <wonderwood><creature name="ww_lizard_worker" enabled="true"/></wonderwood>
            <custom enableAll="true"><creature name="dwarf_fortress_bow" enabled="false"/></custom>
            <all enableAll="true"/>
            </fauna></root>"#;
        let world = |id: &str| World::from_entries(Some(id.into()), tables(xml).unwrap());
        let w = entry("ww_lizard_worker").unwrap();
        let guard = entry("dwarf_fortress_bow").unwrap();
        assert!(world("normal").reason(w, 0).unwrap().contains("奇妙的森林"));
        assert!(world("normal").reason(w, 1).is_none());
        assert!(world("normal").includes(&guard.id));
        assert!(world("wonderwood").includes(&w.id));
        assert!(world("all").reason(w, 0).is_none());
        assert!(world("custom").includes(&w.id));
        assert!(world("custom").reason(guard, 0).is_some());
        assert!(world("custom").reason(guard, 1).is_none());
        assert!(world("normal").reason(entry("rat").unwrap(), 0).is_none());
        assert!(world("unknown").name.is_none());
        assert!(world("unknown").reason(w, 0).is_none());
    }
}
