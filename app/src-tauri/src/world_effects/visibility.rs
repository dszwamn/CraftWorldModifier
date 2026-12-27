//! Temporary visibility is the game's scene-light setting. The two ambient
//! calculations used by the Python implementation and both colour readers
//! must all point at this same writable boolean. Never change a map cell,
//! call Explore, or replace an instruction for this effect.
use super::{transaction, Result, Site, CHANGED, EFFECTS};
use crate::world_session::World;
use ctw_memory::{LiveProcess, MemorySource, STEAM_27594712};
use std::time::Duration;

pub(crate) const KEY: &str = "reveal_map";
const FLAG: u32 = 0xe95a95;
const UNKNOWN: &str = "当前游戏的临时全图可见开关未确认，请刷新";
const RESTORE: &str = "临时全图可见尚未确认关闭，请刷新重试";

fn scene(m: &impl MemorySource, base: u32) -> Result<Site> {
    if base == 0 || m.read_build() != Some(STEAM_27594712) {
        return Err(UNKNOWN.into());
    }
    let address = base.checked_add(FLAG).ok_or(UNKNOWN)?;
    // Verify the relocated pointer itself, in addition to the surrounding
    // reads. A matching zero elsewhere in the data segment proves nothing.
    for (rva, prefix, suffix) in READERS {
        let at = base.checked_add(*rva).ok_or(UNKNOWN)?;
        let mut expected = prefix.to_vec();
        expected.extend(address.to_le_bytes());
        expected.extend(*suffix);
        if m.read(at, expected.len()).as_deref() != Ok(expected.as_slice()) {
            return Err(UNKNOWN.into());
        }
    }
    Ok(Site {
        address,
        off: &[0],
        on: &[1],
        guard: None,
    })
}

// CalculateAmbientLight, CalculateAmbientLightByPoint, GetBlockColor and
// GetPointColor, respectively, on the registered Steam 27594712 image.
const AMBIENT: &[u8] = &[
    0, 0x56, 0x57, 0x8b, 0xf9, 0x74, 0x1b, 0x8b, 0x75, 8, 0x68, 0xff, 0, 0, 0,
];
const READERS: &[(u32, &[u8], &[u8])] = &[
    (0x884456, &[0x80, 0x3d], AMBIENT),
    (0x884666, &[0x80, 0x3d], AMBIENT),
    (0x8b524b, &[0xa0], &[0x84, 0xc0, 0x0f, 0x85, 0x26, 5, 0, 0]),
    (0x8b5814, &[0xa0], &[0x84, 0xc0, 0x0f, 0x85, 0xe8, 0, 0, 0]),
];

fn read(m: &impl MemorySource, base: u32) -> Result<bool> {
    scene(m, base)?.state(m).map_err(|_| UNKNOWN.into())
}

fn change(m: &mut impl MemorySource, base: u32, enabled: bool) -> Result<usize> {
    let site = scene(m, base)?;
    // A single byte of data, no code cache to flush and no map-wide pause.
    transaction(m, &[site], enabled, |_, _| Ok(()))
}

struct Active {
    owner: World,
    // Keep the original handle. A new process with the same name or PID
    // must never receive a cleanup write intended for the old one.
    process: LiveProcess,
}

pub(super) struct Visibility {
    active: Option<Active>,
    watching: bool,
    closing: bool,
}

impl Visibility {
    pub(super) const fn new() -> Self {
        Self {
            active: None,
            watching: false,
            closing: false,
        }
    }

    // Only an off -> on transition made by this instance is ours to undo.
    fn release(&mut self) -> Result<()> {
        if let Some(a) = &mut self.active {
            let base = a.process.base;
            if change(&mut a.process, base, false).is_err()
                && !matches!(ctw_memory::live::checked_pid(crate::GAME_EXE), Ok(pid) if pid != Some(a.owner.pid))
            {
                return Err(RESTORE.into());
            }
            self.active = None;
        }
        Ok(())
    }

    fn observe(&mut self) -> Result<()> {
        if let Some(a) = &mut self.active {
            if a.owner.check(&mut a.process).is_err() {
                return self.release();
            }
            if !read(&a.process, a.process.base)? {
                // The player already turned the setting off inside the game.
                self.active = None;
            }
        }
        Ok(())
    }

    pub(super) fn status(&mut self, p: &LiveProcess) -> Result<bool> {
        self.observe()?;
        read(p, p.base)
    }

    pub(super) fn toggle(&mut self, owner: &World, enabled: bool) -> Result<usize> {
        if self.closing {
            return Err("工具正在退出".into());
        }
        self.observe()?;
        let mut p = owner.open()?;
        let base = p.base;
        if self.active.as_ref().is_some_and(|a| a.owner != *owner) {
            return Err(CHANGED.into());
        }
        let changed = change(&mut p, base, enabled)?;
        if !enabled {
            self.active = None;
            owner.check(&mut p)?;
        } else if changed == 1 {
            self.active = Some(Active {
                owner: owner.clone(),
                process: p,
            });
            let a = self.active.as_mut().unwrap();
            if a.owner.check(&mut a.process).is_err() {
                self.release()?;
                return Err(CHANGED.into());
            }
            if !self.watching {
                self.watching = true;
                if std::thread::Builder::new()
                    .name("scene-visibility".into())
                    .spawn(watch)
                    .is_err()
                {
                    self.watching = false;
                    self.release()?;
                    return Err("无法跟踪当前世界，已关闭临时全图可见".into());
                }
            }
        } else {
            owner.check(&mut p)?;
        }
        Ok(changed)
    }
}

// Only runs while we own the setting. This observer never forces it back on.
fn watch() {
    loop {
        std::thread::sleep(Duration::from_millis(400));
        let mut state = EFFECTS.lock().unwrap_or_else(|e| e.into_inner());
        let _ = state.observe();
        if state.active.is_none() || state.closing {
            state.watching = false;
            return;
        }
    }
}

pub(crate) fn on_exit() {
    let mut state = EFFECTS.lock().unwrap_or_else(|e| e.into_inner());
    state.closing = true;
    if state.release().is_err() {
        // A transient read during a level switch can fail. Only retry on
        // our original handle, and always verify the setting again.
        if let Err(error) = state.release() {
            eprintln!("{error}");
        }
    }
}

#[cfg(test)]
mod tests;
