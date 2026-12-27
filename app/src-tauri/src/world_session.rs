//! Identifies the currently loaded map, not a persistent save slot.
use super::MapDimensions;
use ctw_memory::LiveProcess;

pub(super) fn identity(pid: u32, base: u32, dims: MapDimensions) -> String {
    let (data, world, w, h, x, y) = dims;
    crate::save_snapshots::digest(
        format!(
            "{pid}/{base}/{world}/{data}/{w}/{h}/{}/{}",
            x.to_bits(),
            y.to_bits()
        )
        .as_bytes(),
    )
}

pub(super) fn source(process: &mut LiveProcess) -> Option<String> {
    let base = process.base;
    let dims = crate::map_dimensions(process, base).ok()?;
    crate::map_source_unchanged(process, base, dims).then(|| identity(process.pid, base, dims))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct World {
    pub pid: u32,
    pub token: String,
}
impl World {
    pub fn new(pid: u32, token: String) -> Result<Self, String> {
        if pid == 0
            || token.len() != 64
            || !token
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err("本局标识无效，请重新读取".into());
        }
        Ok(Self { pid, token })
    }
    pub fn check(&self, p: &mut LiveProcess) -> Result<(), String> {
        if p.pid != self.pid
            || !ctw_memory::supports_steam_write(p.read_only_build())
            || source(p).as_ref() != Some(&self.token)
        {
            return Err("当前版本只读或已切换世界，请重新读取".into());
        }
        Ok(())
    }

    /// The current build has a separately reviewed dwarf vital-field path.
    /// Keep that exception local to this feature instead of opening every
    /// write command on the new image.
    pub fn check_vital(&self, p: &mut LiveProcess) -> Result<(), String> {
        let build = p.read_only_build();
        let allowed = ctw_memory::supports_steam_write(build)
            || build == Some(ctw_memory::STEAM_27594712);
        if p.pid != self.pid || !allowed || source(p).as_ref() != Some(&self.token) {
            return Err("当前版本矮人属性写入通道未确认或世界已切换，请重新读取".into());
        }
        Ok(())
    }
    pub fn open(&self) -> Result<LiveProcess, String> {
        let mut p = crate::reviewed_process(self.pid)?;
        self.check(&mut p)?;
        Ok(p)
    }
}
