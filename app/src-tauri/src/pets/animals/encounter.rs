//! Only the actual actor is placed. No construction, terrain edits,
//! quest trigger, event reset or attachment to an existing encounter.
use super::{catalog::Profile, habitat, LiveTable, Observation, PetCell, Species};
use crate::runtime_checks::Layers;
use crate::world_objects::encounters::{self, Scene, Sites};
use ctw_memory::LiveProcess;
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Encounter {
    Kraken,
    Sphinx,
    Captain,
    Arm,
    StrongArm,
    Priest,
    Beetle,
    Shaman,
    Worm,
}
use Encounter::*;

const ALL: [Encounter; 9] = [
    Kraken, Sphinx, Captain, Arm, StrongArm, Priest, Beetle, Shaman, Worm,
];
const PARTS: [&str; 6] = [
    "EyeLeft",
    "EyeRight",
    "TentaclesLeft",
    "TentaclesRight",
    "TentaclesGroundLeft",
    "TentaclesGroundRight",
];
const ALLIES: [&str; 3] = ["scarab_defender", "scarab_assault", "gorgoyle_mummy"];

impl Encounter {
    pub(super) fn of(p: &Profile) -> Option<Self> {
        if p.policy != "event" {
            return None;
        }
        Some(match (p.id.as_str(), p.ai.as_str()) {
            ("kraken", "Kraken") => Kraken,
            ("scorpio_sphinx", "ScorpioSphinx") => Sphinx,
            ("pirate_boss" | "rage_pirate_boss", "PirateBoss") => Captain,
            ("tentacles_middle" | "tentacles_weak", "Tentacles") => Arm,
            ("tentacles_strong", "Tentacles") => StrongArm,
            ("ww_boss" | "raged_ww_boss", "WonderwoodBoss") => Priest,
            ("beetle_boss_stage1" | "beetle_boss_stage2", "beetle_boss") => Beetle,
            ("altar_shaman" | "altar_shaman_mods", "altar_shaman") => Shaman,
            ("worm", "worm") => Worm,
            _ => return None,
        })
    }
    pub(super) fn category(self) -> &'static str {
        match self {
            Arm | StrongArm | Worm => "monster",
            _ => "boss",
        }
    }
    pub(super) fn key(self) -> &'static str {
        match self {
            Kraken => "lake",
            Sphinx => "sphinx",
            Captain => "captain",
            Arm => "arm",
            StrongArm => "arm_large",
            Priest => "priest",
            Beetle => "beetle",
            Shaman => "shaman",
            Worm => "worm",
        }
    }
    // [horizontal radius, rows above, rows below]. This is clearance
    // (the possible path in the worm's case), not an edit rectangle.
    pub(super) fn area(self) -> [usize; 3] {
        match self {
            Kraken => [4, 3, 3],
            Sphinx => [3, 3, 3],
            Arm => [1, 1, 1],
            StrongArm => [1, 2, 2],
            Captain | Shaman => [0, 1, 0],
            Priest | Beetle => [1, 2, 0],
            Worm => [22, 2, 0],
        }
    }
    pub(super) fn hint(self) -> &'static str {
        match self {
            Kraken => "选 9 × 7 的开阔区域中心，可含水。也可选原生海妖池口。",
            Sphinx => "选 7 × 7 干燥空地的中心，远离神庙和建筑。",
            Arm => "选 3 × 3 空地中心，可含水。",
            StrongArm => "选 3 × 5 空地中心，可含水。",
            Captain | Shaman => "选干燥地面，脚下稳固，上方至少留 2 格。",
            Priest | Beetle => "选干燥地面，至少留出 3 × 3 的空间。",
            Worm => "选地下普通土石带。左右各预留 22 格，全程避开建筑、水域和矿脉。",
        }
    }
    pub(super) fn notice(self) -> &'static str {
        match self {
            Kraken => "放置海妖本体，不造水池。可能等生物靠近后才活动，后续触手由游戏决定。",
            Sphinx => "单独放置后会沉睡。通过「管理斯芬克斯」可在本局唤醒，醒来后会攻击居民。",
            Captain => "只生成船长。阵亡时可能波及其他海盗、船只和炮台，并关闭灯塔。",
            Arm | StrongArm => "单独放置触手，不绑定海妖。它可能自行缩回、消失或破坏附近方块。",
            Priest => "仅放置祭司。击杀可能影响配方掉落和关卡进度。",
            Beetle => "从所选阶段开始，可能挖掘、召唤虫群或影响宝箱进度。不会创建虫巢。",
            Shaman => "不创建祭坛或供品。萨满可能挖掘地形或攻击居民。",
            Worm => "会向左或向右挖穿地形。框线标出预留通道，移动方向由游戏决定。",
        }
    }
    pub(super) fn verify(self, c: roxmltree::Node<'_, '_>, inherited: bool) -> bool {
        let id = c.attribute("name").unwrap_or("");
        let value = |key: &str, want: &str| {
            c.children()
                .filter(|n| n.has_tag_name("params"))
                .flat_map(|n| n.children())
                .any(|n| n.has_tag_name(key) && n.attribute("value") == Some(want))
        };
        let tag = |kind: &str, v: &str| {
            c.descendants()
                .any(|n| n.has_tag_name(kind) && n.attribute("name") == Some(v))
        };
        let behavior = |v: &str| {
            c.descendants()
                .any(|n| n.has_tag_name("behaviour") && n.attribute("value") == Some(v))
        };
        // Inherited variants also have to pass catalog::complete_lineage.
        let size = |w, h| value("width", w) && value("height", h);
        match self {
            Kraken => {
                size("500", "400")
                    && value("spine", "kraken")
                    && c.descendants().any(|n| {
                        n.has_tag_name("behaviour")
                            && n.attribute("value") == Some("KrakenTentaclesSpawner")
                            && n.attribute("config") == Some("Kraken/KrakenTentaclesSpawner.xml")
                    })
                    && PARTS.iter().all(|file| {
                        c.descendants().any(|n| {
                            n.attribute("config") == Some(format!("Kraken/{file}.xml").as_str())
                                && n.attribute("behaviour")
                                    == Some(if file.starts_with("Eye") {
                                        "KrakenEye"
                                    } else {
                                        "KrakenTentacles"
                                    })
                        })
                    })
            }
            Sphinx => {
                size("400", "400")
                    && value("spine", "scorpio_sphinx")
                    && behavior("ClickListenerBehaviour")
                    && ["sleep", "sleep_idle", "idle", "spawn", "die"]
                        .iter()
                        .all(|n| tag("state", n))
                    && ALLIES.iter().all(|n| tag("ally", n))
            }
            Arm | StrongArm => {
                value("spine", "tentacles")
                    && tag("state", "show")
                    && match id {
                        "tentacles_weak" => size("70", "60") && value("skin", "small"),
                        "tentacles_middle" => size("70", "70") && value("skin", "middle"),
                        "tentacles_strong" => size("70", "130") && value("skin", "big"),
                        _ => false,
                    }
            }
            Captain => {
                inherited
                    || size("35", "80")
                        && behavior("MonsterLogicBehaviour")
                        && behavior("MeleBattleBehaviour")
            }
            Priest => {
                size("45", "80")
                    && value("spine", "ww_high_priest")
                    && behavior("EarthQuakeBehaviour")
                    && behavior("AnimationBehaviour")
            }
            Beetle => match id {
                "beetle_boss_stage1" => size("120", "120") && value("stage", "stage1"),
                "beetle_boss_stage2" => size("110", "110") && value("stage", "stage2"),
                _ => false,
            },
            Shaman => inherited || size("30", "50"),
            Worm => size("40", "110") && value("distance", "10-20"),
        }
    }
}

mod assets;
pub(super) fn issues(dir: Option<&std::path::Path>) -> BTreeMap<Encounter, String> {
    assets::issues(dir)
}

// Build prefix counts once. A rectangle is usable only when all its
// cells pass; an attractive centre alone is insufficient.
struct Grid {
    stride: usize,
    values: Vec<u32>,
}
impl Grid {
    fn new(w: usize, h: usize, blocked: impl Fn(usize) -> bool) -> Self {
        let stride = w + 1;
        let mut values = vec![0u32; stride * (h + 1)];
        for y in 0..h {
            let mut sum = 0;
            for x in 0..w {
                sum += u32::from(blocked(y * w + x));
                let i = y * stride + x + 1;
                values[i + stride] = values[i] + sum;
            }
        }
        Self { stride, values }
    }
    fn clear(&self, l: usize, t: usize, r: usize, b: usize) -> bool {
        let n = |x, y| self.values[y * self.stride + x];
        n(r + 1, b + 1) + n(l, t) == n(l, b + 1) + n(r + 1, t)
    }
}

pub(super) struct Plan {
    scene: Scene,
    sites: Sites,
    pub(super) masks: BTreeMap<&'static str, String>,
}
impl Plan {
    pub(super) fn new(
        l: &Layers,
        names: &BTreeMap<u16, String>,
        w: i32,
        h: i32,
        scene: Scene,
        mut sites: Sites,
        only: Option<Encounter>,
    ) -> Option<Self> {
        let w = usize::try_from(w).ok()?;
        let h = usize::try_from(h).ok()?;
        let n = w.checked_mul(h)?;
        if w < 3
            || h < 3
            || n > 200000
            || [l.front.len(), l.w2.len(), l.explored.len(), l.water.len()]
                .iter()
                .any(|&s| s != n)
        {
            return None;
        }
        let mut reserved = vec![false; n];
        for &(x, y) in &sites.anchors {
            if (0..w as i32).contains(&x) && (0..h as i32).contains(&y) {
                reserved[y as usize * w + x as usize] = true
            }
        }
        // Physical blocks count even if their corresponding behaviour has
        // not yet appeared in the independent-object list.
        let mut solid = HashSet::new();
        let mut natural = HashSet::from([u16::MAX]);
        let mut events = BTreeMap::new();
        for (&b, name) in names {
            if super::stable(name) {
                solid.insert(b);
            }
            if matches!(
                name.as_str(),
                "dirt" | "dirt1" | "dirt2" | "dirt3" | "dirt4" | "stone" | "granite" | "sand"
            ) {
                natural.insert(b);
            }
            if name.contains("pirate")
                || matches!(
                    name.as_str(),
                    "scorpio_base" | "god_altar" | "beetle_biome_egg_big"
                )
            {
                events.insert(b, name);
            }
        }
        for &b in l.front.iter().chain(&l.w2) {
            if let Some(name) = events.get(&(b as u16)) {
                sites.mark(name)
            }
        }
        let is_natural = |v: i64| natural.contains(&(v as u16));
        let empty = |i: usize| l.front[i] as u16 == u16::MAX;
        let dry = |i: usize| l.water[i] & 31 == 0;
        let forbidden = |i: usize| l.explored[i] != 1 || reserved[i];
        let open = Grid::new(w, h, |i| {
            forbidden(i) || !empty(i) || (!dry(i) && !matches!(l.water[i], 143 | 159))
        });
        let land = Grid::new(w, h, |i| forbidden(i) || !empty(i) || !dry(i));
        let tunnel = Grid::new(w, h, |i| {
            forbidden(i) || !dry(i) || !is_natural(l.front[i]) || !is_natural(l.w2[i])
        });
        let anchors = Grid::new(w, h, |i| reserved[i]);
        let fit_ground = |i: usize| !forbidden(i) && dry(i) && solid.contains(&(l.front[i] as u16));
        let base = (0..n)
            .map(|i| {
                if l.explored[i] != 1 {
                    b'?'
                } else if !empty(i) {
                    b'#'
                } else if !dry(i) {
                    b'~'
                } else {
                    b'.'
                }
            })
            .collect::<Vec<_>>();
        let mut masks = BTreeMap::new();
        for mode in ALL {
            if only.is_some_and(|r| r != mode) {
                continue;
            }
            let mut mask = base.clone();
            let [radius, up, down] = mode.area();
            if w <= radius * 2 + 2 || h <= up + down + 2 {
                masks.insert(mode.key(), String::from_utf8(mask).ok()?);
                continue;
            }
            // Preserve the vanilla granite basin as an additional valid
            // site, without consulting a world name or constructing a pool.
            let pool = if mode == Kraken {
                habitat::lake(l, names, w as i32, h as i32)
            } else {
                Vec::new()
            };
            for y in (up + 1)..(h - down - 1) {
                for x in (radius + 1)..(w - radius - 1) {
                    let i = y * w + x;
                    let (a, b, c, d) = (x - radius, y - up, x + radius, y + down);
                    let ok = match mode {
                        Kraken => {
                            open.clear(a, b, c, d)
                                || (pool.get(i) == Some(&b'+') && anchors.clear(a, b, c, d))
                        }
                        Arm | StrongArm => open.clear(a, b, c, d),
                        Sphinx => land.clear(a, b, c, d),
                        Worm => {
                            // The constructor picks one of the two directions.
                            // The game travels 10..20 cells and tunnels until it
                            // encounters two solid rows. Keep both ends capped.
                            let cap = |j| !empty(j) && !empty(j - w);
                            y >= h / 2
                                && y + 3 < h
                                && cap(i)
                                && tunnel.clear(a, b, c, d)
                                && (20..=22).any(|v| cap(i - v))
                                && (20..=22).any(|v| cap(i + v))
                        }
                        _ => land.clear(a, b, c, d) && fit_ground(i + w),
                    };
                    if ok {
                        mask[i] = b'+'
                    }
                }
            }
            masks.insert(mode.key(), String::from_utf8(mask).ok()?);
        }
        Some(Self {
            scene,
            sites,
            masks,
        })
    }

    pub(super) fn valid(&self, r: Encounter, i: usize) -> bool {
        self.masks.get(r.key()).and_then(|v| v.as_bytes().get(i)) == Some(&b'+')
    }
    pub(super) fn notice(&self, r: Encounter) -> String {
        if r == Captain && self.scene.lighthouse {
            "本局有灯塔。船长阵亡可能关掉灯塔并清除后来出现的海盗、船只和炮台。只生成船长。".into()
        } else {
            r.notice().into()
        }
    }
    fn conflicts(&self, r: Encounter) -> Option<&'static str> {
        let s = &self.scene;
        let blocked = |k| s.uncertain.contains(k);
        let seen = |f| {
            s.actors
                .iter()
                .any(|a| super::entry(&a.name).and_then(Encounter::of) == Some(f))
        };
        match r {
            Kraken if blocked("kraken") || seen(Kraken) => {
                Some("地图上已有海妖或仍在退场，暂不能重复放置。")
            }
            Sphinx if s.base || self.sites.temple || blocked("scorpio_sphinx") || seen(Sphinx) => {
                Some("当前地图已有斯芬克斯或神庙底座，请勿重复触发。")
            }
            Captain if s.pirates || self.sites.ship => {
                Some("已有船长、海盗或海盗船设施。船长阵亡会影响它们，请等事件结束。")
            }
            Priest if blocked("forest") || seen(Priest) => {
                Some("本局已有高级祭司或变体，请先核对名单。")
            }
            Beetle if s.hive || self.sites.brood => {
                Some("当前已有甲虫首领或虫巢事件，避免重复结算。")
            }
            Shaman if s.shaman || self.sites.altar => {
                Some("当前已有祭坛或萨满，请先完成原来的事件。")
            }
            Worm if s.giant => Some("本局已有巨型蠕虫。请等它离开后再选点。"),
            Arm | StrongArm if blocked("tentacles") => Some("有触手状态尚未确认，请先刷新名单。"),
            _ => None,
        }
    }
    // An altar has shared world effects. Outside that event, allow one
    // independently identified opposite profile, never two of the same ID.
    fn opposite_alone(&self, target: &str, rows: &[Observation]) -> bool {
        if self.sites.altar || !self.scene.shaman || self.scene.shaman_objects.len() != 1 {
            return false;
        }
        let other = match target {
            "altar_shaman" => "altar_shaman_mods",
            "altar_shaman_mods" => "altar_shaman",
            _ => return false,
        };
        let mut matches = rows
            .iter()
            .filter(|a| matches!(a.species, Some("altar_shaman" | "altar_shaman_mods")));
        let Some(old) = matches.next() else {
            return false;
        };
        matches.next().is_none()
            && old.identified()
            && old.species == Some(other)
            && old.object.checked_add(0x4c) == Some(self.scene.shaman_objects[0])
    }
    pub(super) fn reason(
        &self,
        target: &str,
        mode: Encounter,
        known: &HashSet<String>,
        live: &LiveTable,
        rows: &[Observation],
    ) -> Option<String> {
        let separate = mode == Shaman && self.opposite_alone(target, rows);
        if !separate {
            if let Some(why) = self.conflicts(mode) {
                return Some(why.into());
            }
        }
        if !separate
            && !matches!(mode, Arm | StrongArm)
            && rows
                .iter()
                .filter(|a| a.alive)
                .filter_map(|a| a.species)
                .any(|s| {
                    super::entry(s).and_then(Encounter::of) == Some(mode)
                        || (mode == Captain && s.contains("pirate_"))
                })
        {
            return Some("本局已有同组生物。请等原来的事件结束后再放置。".into());
        }
        let parts: &[&str] = match mode {
            Kraken => &["tentacles_weak", "tentacles_middle"],
            Sphinx => &ALLIES,
            Beetle => &["beetle_boss_stage2", "beetle_warrior", "beetle_worker"],
            _ => &[],
        };
        if parts
            .iter()
            .any(|&v| !known.contains(v) || (!live.allows(v) && !live.is_guest(v)))
        {
            return Some("缺少配套物种，或当前世界已明确停用配套物种。".into());
        }
        if !self.masks.get(mode.key()).is_some_and(|v| v.contains('+')) {
            return Some(format!("没有符合条件的已探索区域。{}", mode.hint()));
        }
        None
    }
}

// Last check before entering the existing named-creature request. A stale
// ticket cannot retain an old location or ignore a newly arrived ship.
pub(in crate::pets) fn verify_site(
    p: &mut LiveProcess,
    kind: Species,
    expected_guest: Option<super::Guest>,
    target: Option<PetCell>,
) -> Result<(i32, i32, &'static str), String> {
    let mode = kind.encounter().ok_or("生物与落点规则不符")?;
    let c = target.ok_or("请在地图上选点")?;
    let base = p.base;
    let dims = crate::map_dimensions(p, base)?;
    let (_, world, w, h, ..) = dims;
    if !(1..w - 1).contains(&c.col) || !(1..h - 1).contains(&c.row) {
        return Err("落点超出地图".into());
    }
    let live = LiveTable::read(p, base, world)?;
    if live.guest(kind) != expected_guest {
        return Err("本次选点的世界生物配置已变化，请重新核对".into());
    }
    if !live.allows(kind.id()) && !live.is_guest(kind.id()) {
        return Err("本局已停用该物种".into());
    }
    let names = crate::map_edit::structure_names(p, world)?;
    let layers = crate::runtime_checks::read_layers(p, base, dims)?;
    let scene = encounters::read(p, base, dims)?;
    let sites = encounters::sites(p, dims)?;
    let plan = Plan::new(&layers, &names, w, h, scene, sites, Some(mode))
        .ok_or("地形不完整，未提交生成")?;
    if let Some(why) = plan.conflicts(mode) {
        if mode != Shaman
            || plan.sites.altar
            || !plan.opposite_alone(kind.id(), &super::snapshot(p)?)
        {
            return Err(why.into());
        }
    }
    if !plan.valid(mode, c.row as usize * w as usize + c.col as usize)
        || !crate::map_source_unchanged(p, base, dims)
    {
        return Err("场地或世界已变化，请重新选点".into());
    }
    Ok((c.col, c.row, mode.key()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pets::animals::catalog::{book, entry};
    #[test]
    fn independent_shaman_requires_exact_other_actor_without_altar() {
        let mut a = map(&land(W, H), Sites::default());
        a.scene.shaman = true;
        a.scene.shaman_objects.push(0x1004c);
        let old = Observation {
            object: 0x10000,
            serial: Some(90),
            species: Some("altar_shaman_mods"),
            alive: true,
            pos: Some(PetCell { col: 14, row: 10 }),
            mob: None,
        };
        let rows = std::slice::from_ref(&old);
        assert!(a.opposite_alone("altar_shaman", rows));
        assert!(!a.opposite_alone("altar_shaman_mods", rows));
        assert!(!a.opposite_alone("altar_shaman", &[]));
        assert!(!a.opposite_alone("altar_shaman", &[old.clone(), old.clone()]));
        a.sites.altar = true;
        assert!(!a.opposite_alone("altar_shaman", rows));
        a.sites.altar = false;
        a.scene.shaman_objects[0] += 1;
        assert!(!a.opposite_alone("altar_shaman", rows));
    }
    fn land(w: usize, h: usize) -> Layers {
        Layers {
            front: vec![65535; w * h],
            w2: vec![65535; w * h],
            water: vec![0; w * h],
            bg: vec![0; w * h],
            explored: vec![1; w * h],
        }
    }
    const W: usize = 70;
    const H: usize = 31;
    fn map(l: &Layers, extra: Sites) -> Plan {
        let names = BTreeMap::from([
            (0, "dirt".to_owned()),
            (1, "dirt_iron".to_owned()),
            (2, "pirate_cannon".to_owned()),
            (3, "chair".to_owned()),
            (4, "lava".to_owned()),
            (5, "stone".to_owned()),
        ]);
        Plan::new(l, &names, W as i32, H as i32, Scene::default(), extra, None).unwrap()
    }
    #[test]
    fn exact_fourteen_sites_are_not_general_animal_paths() {
        let selected: Vec<_> = book()
            .iter()
            .filter(|p| Encounter::of(p).is_some())
            .collect();
        assert_eq!(selected.len(), 14);
        for p in selected {
            let s = Species::picker(&p.id).unwrap();
            assert!(Species::parse(&p.id).is_err());
            assert!(p.single() && s.needs_site() && !s.wet());
            assert!(matches!(
                super::super::route(p),
                Some(super::super::Route::Encounter(_))
            ));
            assert_eq!(
                s.scene_actor(),
                matches!(
                    s.encounter().unwrap(),
                    Kraken | Sphinx | Arm | StrongArm | Priest
                )
            );
        }
        for id in [
            "worker",
            "worker_female",
            "hero_werewolf",
            "ww_shield_beetle_tail",
        ] {
            assert!(Species::picker(id).is_err());
            assert!(Encounter::of(entry(id).unwrap()).is_none());
        }
        let carrier = Species::picker("imp_cargo").unwrap();
        assert!(carrier.encounter().is_none());
        assert!(matches!(
            super::super::route(carrier.profile()),
            Some(super::super::Route::Carrier)
        ));
        assert!(Species::parse("imp_cargo").is_err());
        assert!(carrier.profile().single());
    }
    #[test]
    fn large_bodies_check_edges_interior_water_fog_and_fixed_anchors() {
        let mut l = land(W, H);
        let c = 16 * W + 36;
        let site = map(&l, Sites::default());
        for r in [Kraken, Sphinx, Arm, StrongArm] {
            let [x, u, d] = r.area();
            assert!(site.valid(r, c));
            for at in [
                x + 16 * W,
                W - 1 - x + 16 * W,
                u * W + 36,
                (H - 1 - d) * W + 36,
            ] {
                assert!(!site.valid(r, at), "edge {r:?}");
            }
            for at in [c, c + x + W * d, c - x - W * u] {
                l.front[at] = 3;
                assert!(!map(&l, Sites::default()).valid(r, c));
                l.front[at] = 65535;
                l.explored[at] = 0;
                assert!(!map(&l, Sites::default()).valid(r, c));
                l.explored[at] = 1;
                let anchor = Sites {
                    anchors: vec![((at % W) as i32, (at / W) as i32)],
                    ..Default::default()
                };
                assert!(!map(&l, anchor).valid(r, c));
            }
        }
        l.water[c] = 159;
        let site = map(&l, Sites::default());
        assert!(site.valid(Kraken, c) && site.valid(StrongArm, c));
        assert!(!site.valid(Sphinx, c));
        l.water[c] = 7;
        assert!(!map(&l, Sites::default()).valid(Kraken, c));
        l.water[c] = 0;
        l.front[c + 4] = 4;
        let site = map(&l, Sites::default());
        assert!(!site.valid(Kraken, c) && site.valid(Sphinx, c));
        l.explored.pop();
        assert!(Plan::new(
            &l,
            &BTreeMap::new(),
            W as i32,
            H as i32,
            Scene::default(),
            Sites::default(),
            None
        )
        .is_none());
    }
    #[test]
    fn ship_or_unresolved_boss_blocks_only_its_group() {
        let mut l = land(W, H);
        let c = 16 * W + 37;
        l.front[c + W] = 5;
        let mut site = map(&l, Sites::default());
        site.scene.lighthouse = true;
        assert!(
            site.valid(Captain, c)
                && site.valid(Priest, c)
                && site.valid(Beetle, c)
                && site.valid(Shaman, c)
        );
        assert!(site.conflicts(Captain).is_none() && site.notice(Captain).contains("灯塔"));
        site.scene.pirates = true;
        assert!(site.conflicts(Captain).is_some() && site.conflicts(Sphinx).is_none());
        site.scene.uncertain.insert("kraken");
        site.scene.base = true;
        assert!(site.conflicts(Kraken).is_some() && site.conflicts(Sphinx).is_some());
        site.scene.shaman = true;
        site.scene.hive = true;
        site.scene.giant = true;
        for r in [Shaman, Beetle, Worm] {
            assert!(site.conflicts(r).is_some())
        }
        l.w2[c + 9] = 2;
        l.front[c - 1] = 3;
        let site = map(&l, Sites::default());
        assert!(site.conflicts(Captain).is_some() && site.conflicts(Priest).is_none());
        assert!(!site.valid(Beetle, c) && site.valid(Shaman, c));
        l.w2[c + 9] = 65535;
        l.front[c + W] = 65535;
        let site = map(&l, Sites::default());
        assert!(site.conflicts(Captain).is_none() && !site.valid(Captain, c));
    }
    #[test]
    fn giant_worm_requires_both_tunnel_ends_and_protects_the_full_lane() {
        let mut l = land(W, H);
        let c = 19 * W + 36;
        for at in [c, c - W, c - 21, c - 21 - W, c + 21, c + 21 - W] {
            l.front[at] = 0;
        }
        let site = map(&l, Sites::default());
        assert!(site.valid(Worm, c) && !site.valid(Worm, c + 2));
        for at in [c - 22, c - 22 - 2 * W, c + 22, c - 2 * W, c] {
            l.w2[at] = 3;
            assert!(!map(&l, Sites::default()).valid(Worm, c));
            l.w2[at] = 65535;
            let saved = l.front[at];
            l.front[at] = 1;
            assert!(!map(&l, Sites::default()).valid(Worm, c));
            l.front[at] = saved;
            l.water[at] = 143;
            assert!(!map(&l, Sites::default()).valid(Worm, c));
            l.water[at] = 0;
        }
        l.front[c - 21] = 65535;
        assert!(!map(&l, Sites::default()).valid(Worm, c));
    }
    #[test]
    fn changing_the_stage_or_terrain_behavior_rejects_the_definition() {
        let tag = |r: Encounter, s: &str| {
            r.verify(roxmltree::Document::parse(s).unwrap().root_element(), false)
        };
        let level = r#"<creature name="beetle_boss_stage1"><params><stage value="stage1"/><height value="120"/><width value="120"/></params></creature>"#;
        assert!(tag(Beetle, level));
        assert!(!tag(
            Beetle,
            &level.replace("value=\"stage1\"", "value=\"stage2\"")
        ));
        let worm = r#"<creature name="worm"><params><height value="110"/><width value="40"/><distance value="10-20"/></params></creature>"#;
        assert!(tag(Worm, worm));
        assert!(!tag(Worm, &worm.replace("10-20", "30-80")));
        for r in [Kraken, Sphinx, Captain, Arm, StrongArm, Priest, Shaman] {
            assert!(!tag(r, worm));
        }
    }
}
