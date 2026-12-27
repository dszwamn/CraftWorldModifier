//! Memory access layer: the abstraction that makes the risky half testable.
//!
//! The Python original talks to Pymem directly (`pm.read_int(...)`) from ~450
//! call sites. That is untestable without a live game. This crate puts a
//! `MemorySource` boundary under everything so the same code can run against:
//!
//!   * `MockMemory`  — unit tests and the conformance corpus
//!   * `RecordedMemory` (see `recorded.rs`) — a captured region image, offline
//!   * `LiveProcess` (see `live.rs`, Windows) — the real game
//!
//! Two semantics matter more than they look:
//!
//!   1. **Every write is journalled with its previous bytes.** The rollback in
//!      `_paused_memory_transaction` restores saved bytes in reverse order; if
//!      the journal loses the old bytes, a failed batch write leaves the game
//!      half-modified. The journal is also the oracle for differential tests:
//!      we compare *what was written, in what order*, not the final image.
//!   2. **A read must be fully inside one region.** Pymem raises rather than
//!      returning short data; a partial read that silently returns fewer bytes
//!      would turn a bad pointer into plausible-looking garbage.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemError {
    /// Address range is not mapped, or the read crossed a region boundary.
    Unmapped { addr: u32, len: usize },
    /// The underlying process refused the operation.
    Io(String),
}

impl std::fmt::Display for MemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MemError::Unmapped { addr, len } => {
                write!(f, "unmapped read at 0x{addr:X} (+{len})")
            }
            MemError::Io(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for MemError {}

pub type Result<T> = std::result::Result<T, MemError>;

#[cfg(windows)]
pub mod live;

#[cfg(windows)]
pub use live::{find_pid, module_extent, LiveProcess, Region};

/// The executable's CodeView identity selects read and write support independently.
mod read_build;
pub use read_build::{
    matches_steam_read_build, supports_steam_read, supports_steam_write, STEAM_27313933,
    STEAM_27408575, STEAM_27501645, STEAM_27594712,
};

pub trait MemorySource {
    fn read_build(&self) -> Option<u32> {
        None
    }
    fn read(&self, addr: u32, len: usize) -> Result<Vec<u8>>;
    fn write(&mut self, addr: u32, bytes: &[u8]) -> Result<()>;

    /// A narrowly reviewed live-process write channel. It remains disabled
    /// for ordinary sources and mocks unless a caller explicitly enables it.
    fn write_override_enabled(&self) -> bool {
        false
    }

    /// 可写的私有已提交区域。
    ///
    /// 只用于「在堆里找对象」这类扫描（时间对象、法术属性记录）。
    /// 不支持枚举的实现返回空 —— 扫描方要能区分「没有区域」和「不枚举」。
    fn writable_private_regions(&self) -> Vec<Region> {
        Vec::new()
    }
}

// ───────────────────────── one journalled write ─────────────────────────

/// One applied write, with the bytes it replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    pub addr: u32,
    pub old: Vec<u8>,
    pub new: Vec<u8>,
}

impl Write {
    /// `0x1A4F2C80`, `DEADBEEF`, … — the runner turns these into JSON.
    pub fn addr_hex(&self) -> String {
        format!("0x{:X}", self.addr)
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{:02X}", byte));
    }
    out
}

// ───────────────────────── mock source ─────────────────────────

/// A set of byte regions, used by unit tests and the conformance runner.
#[derive(Debug, Clone, Default)]
pub struct MockMemory {
    regions: Vec<(u32, Vec<u8>)>,
}

impl MockMemory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn map(&mut self, base: u32, bytes: Vec<u8>) -> &mut Self {
        self.regions.push((base, bytes));
        self
    }

    /// 当前各区域的字节快照，供差分测试比对最终状态。
    pub fn snapshot(&self) -> Vec<(u32, Vec<u8>)> {
        self.regions
            .iter()
            .map(|(base, data)| (*base, data.clone()))
            .collect()
    }
    fn locate(&self, addr: u32, len: usize) -> Option<(&Vec<u8>, usize)> {
        for (base, data) in &self.regions {
            let end = *base as u64 + data.len() as u64;
            if (addr as u64) >= *base as u64 && (addr as u64) + len as u64 <= end {
                return Some((data, (addr - base) as usize));
            }
        }
        None
    }
}

impl MemorySource for MockMemory {
    fn read(&self, addr: u32, len: usize) -> Result<Vec<u8>> {
        match self.locate(addr, len) {
            Some((data, offset)) => Ok(data[offset..offset + len].to_vec()),
            None => Err(MemError::Unmapped { addr, len }),
        }
    }

    fn write(&mut self, addr: u32, bytes: &[u8]) -> Result<()> {
        match self.locate(addr, bytes.len()) {
            Some((_, offset)) => {
                for (base, data) in &mut self.regions {
                    let end = *base as u64 + data.len() as u64;
                    if (addr as u64) >= *base as u64 && (addr as u64) + bytes.len() as u64 <= end {
                        let start = (addr - *base) as usize;
                        data[start..start + bytes.len()].copy_from_slice(bytes);
                        return Ok(());
                    }
                    let _ = (end, offset);
                }
                Err(MemError::Unmapped {
                    addr,
                    len: bytes.len(),
                })
            }
            None => Err(MemError::Unmapped {
                addr,
                len: bytes.len(),
            }),
        }
    }
}

// ───────────────────────── typed access ─────────────────────────

/// Typed reads/writes with a journal, mirroring the Pymem calls in the original.
pub struct Memory<S: MemorySource> {
    pub source: S,
    /// Every write applied since the last `clear_journal`, oldest first.
    pub journal: Vec<Write>,
    pub recording: bool,
}

impl<S: MemorySource> Memory<S> {
    pub fn new(source: S) -> Self {
        Self {
            source,
            journal: Vec::new(),
            recording: true,
        }
    }

    pub fn clear_journal(&mut self) {
        self.journal.clear();
    }

    pub fn read_bytes(&self, addr: u32, len: usize) -> Result<Vec<u8>> {
        self.source.read(addr, len)
    }

    pub fn write_bytes(&mut self, addr: u32, bytes: &[u8]) -> Result<()> {
        let old = self.source.read(addr, bytes.len())?;
        self.source.write(addr, bytes)?;
        if self.recording {
            self.journal.push(Write {
                addr,
                old,
                new: bytes.to_vec(),
            });
        }
        Ok(())
    }

    pub fn read_i32(&self, addr: u32) -> Result<i32> {
        let raw = self.read_bytes(addr, 4)?;
        Ok(i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    }

    pub fn read_u32(&self, addr: u32) -> Result<u32> {
        let raw = self.read_bytes(addr, 4)?;
        Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    }

    pub fn read_i64(&self, addr: u32) -> Result<i64> {
        let raw = self.read_bytes(addr, 8)?;
        let mut buf = [0u8; 8];
        buf.copy_from_slice(&raw);
        Ok(i64::from_le_bytes(buf))
    }

    pub fn read_f32(&self, addr: u32) -> Result<f32> {
        let raw = self.read_bytes(addr, 4)?;
        Ok(f32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
    }

    pub fn read_f64(&self, addr: u32) -> Result<f64> {
        let raw = self.read_bytes(addr, 8)?;
        let mut buf = [0u8; 8];
        buf.copy_from_slice(&raw);
        Ok(f64::from_le_bytes(buf))
    }

    pub fn read_bool(&self, addr: u32) -> Result<bool> {
        Ok(self.read_bytes(addr, 1)?[0] != 0)
    }

    /// ASCII/UTF-8 string up to `max_len`, stopping at the first NUL.
    pub fn read_string(&self, addr: u32, max_len: usize) -> Result<String> {
        let raw = self.read_bytes(addr, max_len)?;
        let end = raw.iter().position(|b| *b == 0).unwrap_or(raw.len());
        Ok(String::from_utf8_lossy(&raw[..end]).into_owned())
    }

    pub fn write_i32(&mut self, addr: u32, value: i32) -> Result<()> {
        self.write_bytes(addr, &value.to_le_bytes())
    }

    pub fn write_u32(&mut self, addr: u32, value: u32) -> Result<()> {
        self.write_bytes(addr, &value.to_le_bytes())
    }

    pub fn write_i64(&mut self, addr: u32, value: i64) -> Result<()> {
        self.write_bytes(addr, &value.to_le_bytes())
    }

    pub fn write_f32(&mut self, addr: u32, value: f32) -> Result<()> {
        self.write_bytes(addr, &value.to_le_bytes())
    }

    pub fn write_f64(&mut self, addr: u32, value: f64) -> Result<()> {
        self.write_bytes(addr, &value.to_le_bytes())
    }

    pub fn write_bool(&mut self, addr: u32, value: bool) -> Result<()> {
        self.write_bytes(addr, &[u8::from(value)])
    }

    /// Restore every journalled write, newest first.
    ///
    /// Reverse order matters: two writes to the same address must unwind in the
    /// opposite order they were applied, otherwise the earlier `old` bytes are
    /// overwritten by the later ones and the rollback is a no-op.
    pub fn rollback(&mut self) -> Result<usize> {
        let writes: Vec<Write> = self.journal.drain(..).collect();
        let count = writes.len();
        for write in writes.into_iter().rev() {
            self.source.write(write.addr, &write.old)?;
        }
        Ok(count)
    }
}

// ───────────────────────── transaction ─────────────────────────

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Snapshot { addr: u32, size: usize },
    WriteI32 { addr: u32, value: i32 },
    WriteF32 { addr: u32, value: f32 },
    WriteBytes { addr: u32, bytes: Vec<u8> },
    VerifyI32 { addr: u32, expect: i32 },
    VerifyBytes { addr: u32, expect: Vec<u8> },
    Fail(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransactionOutcome {
    pub ok: bool,
    pub error: Option<String>,
    pub journal: Vec<Write>,
    pub rolled_back: usize,
}

/// Run steps against `memory`, rolling everything back if any step fails.
///
/// Mirrors `_paused_memory_transaction`: snapshot before writing, read back to
/// verify, and on failure restore every saved byte before the game resumes.
pub fn run_transaction<S: MemorySource>(
    memory: &mut Memory<S>,
    steps: &[Step],
) -> TransactionOutcome {
    memory.clear_journal();

    // `snapshot(addr, size)` only reads; the value of snapshotting is that a
    // later rollback has the bytes. Journalling already captures them, so this
    // step exists to keep the call sequence identical to the Python version and
    // to fail early when the address is unmapped.
    let mut snapshots: Vec<(u32, usize)> = Vec::new();
    let mut seen: Vec<(u32, usize)> = Vec::new();

    for step in steps {
        let outcome: Result<()> = (|| match step {
            Step::Snapshot { addr, size } => {
                if !seen.contains(&(*addr, *size)) {
                    memory.read_bytes(*addr, *size)?;
                    seen.push((*addr, *size));
                    snapshots.push((*addr, *size));
                }
                Ok(())
            }
            Step::WriteI32 { addr, value } => memory.write_i32(*addr, *value),
            Step::WriteF32 { addr, value } => memory.write_f32(*addr, *value),
            Step::WriteBytes { addr, bytes } => memory.write_bytes(*addr, bytes),
            Step::VerifyI32 { addr, expect } => {
                let actual = memory.read_i32(*addr)?;
                if actual != *expect {
                    return Err(MemError::Io(format!(
                        "verify failed at 0x{addr:X}: expected {expect}, read {actual}"
                    )));
                }
                Ok(())
            }
            Step::VerifyBytes { addr, expect } => {
                let actual = memory.read_bytes(*addr, expect.len())?;
                if &actual != expect {
                    return Err(MemError::Io(format!(
                        "verify failed at 0x{addr:X}: expected {}, read {}",
                        hex(expect),
                        hex(&actual)
                    )));
                }
                Ok(())
            }
            Step::Fail(message) => Err(MemError::Io(message.clone())),
        })();

        if let Err(error) = outcome {
            let journal = memory.journal.clone();
            let rolled_back = match memory.rollback() {
                Ok(count) => count,
                Err(_) => 0,
            };
            return TransactionOutcome {
                ok: false,
                error: Some(error.to_string()),
                journal,
                rolled_back,
            };
        }
    }

    TransactionOutcome {
        ok: true,
        error: None,
        journal: memory.journal.clone(),
        rolled_back: 0,
    }
}

// ───────────────────────── tests ─────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn memory() -> Memory<MockMemory> {
        let mut source = MockMemory::new();
        source.map(0x1000, vec![0u8; 16]);
        source.map(0x2000, vec![0xFFu8; 8]);
        Memory::new(source)
    }

    #[test]
    fn reads_are_little_endian() {
        let mut mem = memory();
        mem.write_bytes(0x1000, &[0x78, 0x56, 0x34, 0x12]).unwrap();
        assert_eq!(mem.read_u32(0x1000).unwrap(), 0x12345678);
        assert_eq!(mem.read_i32(0x1000).unwrap(), 0x12345678);
    }

    #[test]
    fn negative_ints_round_trip() {
        let mut mem = memory();
        mem.write_i32(0x1000, -7).unwrap();
        assert_eq!(mem.read_i32(0x1000).unwrap(), -7);
        assert_eq!(mem.read_u32(0x1000).unwrap(), 0xFFFF_FFF9);
    }

    #[test]
    fn floats_keep_their_bit_pattern() {
        let mut mem = memory();
        mem.write_f32(0x1000, 1.5).unwrap();
        assert_eq!(mem.read_f32(0x1000).unwrap(), 1.5);
        assert_eq!(
            mem.read_bytes(0x1000, 4).unwrap(),
            vec![0x00, 0x00, 0xC0, 0x3F]
        );
    }

    #[test]
    fn reads_must_stay_inside_one_region() {
        let mem = memory();
        assert!(mem.read_bytes(0x0FFE, 4).is_err());
        assert!(mem.read_bytes(0x1000, 17).is_err());
        assert!(mem.read_bytes(0x1000, 16).is_ok());
    }

    #[test]
    fn strings_stop_at_nul() {
        let mut mem = memory();
        mem.write_bytes(0x1000, b"abc\0def\0").unwrap();
        assert_eq!(mem.read_string(0x1000, 8).unwrap(), "abc");
        assert_eq!(mem.read_string(0x1004, 4).unwrap(), "def");
    }

    #[test]
    fn journal_records_old_bytes() {
        let mut mem = memory();
        mem.write_i32(0x1000, 0x11223344).unwrap();
        mem.write_i32(0x1000, 0x55667788).unwrap();
        assert_eq!(mem.journal.len(), 2);
        assert_eq!(mem.journal[0].old, vec![0, 0, 0, 0]);
        assert_eq!(mem.journal[1].old, vec![0x44, 0x33, 0x22, 0x11]);
    }

    #[test]
    fn rollback_restores_in_reverse() {
        let mut mem = memory();
        mem.write_i32(0x1000, 0x11223344).unwrap();
        mem.write_i32(0x1000, 0x55667788).unwrap();
        assert_eq!(mem.rollback().unwrap(), 2);
        assert_eq!(mem.read_i32(0x1000).unwrap(), 0);
    }

    #[test]
    fn transaction_rolls_back_when_a_write_is_unmapped() {
        let mut mem = memory();
        mem.write_i32(0x2000, 0x0A0B0C0D).unwrap();
        mem.clear_journal();

        let steps = vec![
            Step::Snapshot {
                addr: 0x1000,
                size: 4,
            },
            Step::WriteI32 {
                addr: 0x1000,
                value: 42,
            },
            Step::WriteI32 {
                addr: 0x9000,
                value: 1,
            },
        ];
        let outcome = run_transaction(&mut mem, &steps);
        assert!(!outcome.ok);
        assert_eq!(outcome.journal.len(), 1);
        assert_eq!(outcome.rolled_back, 1);
        assert_eq!(
            mem.read_i32(0x1000).unwrap(),
            0,
            "partial write must be undone"
        );
        assert_eq!(
            mem.read_i32(0x2000).unwrap(),
            0x0A0B0C0D,
            "untouched address intact"
        );
    }

    #[test]
    fn transaction_rolls_back_on_failed_verify() {
        let mut mem = memory();
        let steps = vec![
            Step::WriteI32 {
                addr: 0x1000,
                value: 5,
            },
            Step::VerifyI32 {
                addr: 0x1000,
                expect: 6,
            },
        ];
        let outcome = run_transaction(&mut mem, &steps);
        assert!(!outcome.ok);
        assert!(outcome.error.unwrap().contains("verify failed"));
        assert_eq!(mem.read_i32(0x1000).unwrap(), 0);
    }

    #[test]
    fn transaction_keeps_writes_on_success() {
        let mut mem = memory();
        let steps = vec![
            Step::WriteI32 {
                addr: 0x1000,
                value: 9,
            },
            Step::VerifyI32 {
                addr: 0x1000,
                expect: 9,
            },
        ];
        let outcome = run_transaction(&mut mem, &steps);
        assert!(outcome.ok);
        assert_eq!(outcome.journal.len(), 1);
        assert_eq!(mem.read_i32(0x1000).unwrap(), 9);
    }

    #[test]
    fn snapshot_is_deduplicated() {
        let mut mem = memory();
        let steps = vec![
            Step::Snapshot {
                addr: 0x1000,
                size: 4,
            },
            Step::Snapshot {
                addr: 0x1000,
                size: 4,
            },
            Step::WriteI32 {
                addr: 0x1000,
                value: 1,
            },
        ];
        let outcome = run_transaction(&mut mem, &steps);
        assert!(outcome.ok);
        assert_eq!(outcome.journal.len(), 1);
    }
}
