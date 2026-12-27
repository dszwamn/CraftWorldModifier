//! Steam 27594712 inventory action. Runs in the same saved-register frame
//! as other typed game operations. No method, code or address is supplied by
//! the WebView. See the version guard before editing the panel layout.
use super::*;

struct Craft<'a> {
    out: &'a mut Vec<u8>,
    frame: u32,
    job: Inputs,
}
impl Craft<'_> {
    fn emit(&mut self, b: &[u8]) {
        self.out.extend_from_slice(b);
    }
    fn word(&mut self, v: u32) {
        self.emit(&v.to_le_bytes());
    }
    fn branch(&mut self, b: &[u8]) -> usize {
        self.emit(b);
        let at = self.out.len();
        self.word(0);
        at
    }
    fn finish(&mut self, branch: usize) {
        let delta = (self.out.len() - branch - 4) as u32;
        self.out[branch..branch + 4].copy_from_slice(&delta.to_le_bytes());
    }
    fn call(&mut self, rva: u32) {
        self.emit(&[0xe8]);
        let next = self.frame.wrapping_add(self.out.len() as u32 + 4);
        self.word(self.job.base.wrapping_add(rva).wrapping_sub(next));
    }
    fn get(&mut self, id: u32) {
        self.emit(&[0x68]);
        self.word(id);
        self.emit(&[0x89, 0xf1]); // World
        self.call(version::GET);
    }
    fn reserve(&mut self, delta: i8) {
        self.emit(&[0x6a, 0, 0x6a, 0, 0x6a, delta as u8, 0x68]);
        self.word(self.job.id);
        self.emit(&[0x89, 0xf1]);
        self.call(version::CHANGE);
        self.emit(&[0x84, 0xc0]); // bool is returned in AL
    }
    fn reason(&mut self, v: u32) {
        self.emit(&[0xc7, 0x47, 0x0c]);
        self.word(v);
    }
    fn guard_word(&mut self, addr: u32, v: u32) -> usize {
        self.emit(&[0x81, 0x3d]);
        self.word(addr);
        self.word(v);
        self.branch(&[0x0f, 0x85])
    }
}

// The inventory dialog normally moves one item onto the table, runs
// BackCraft, then reserves the next item. Here each iteration reserves
// only its own item. Never leave an extra unit on a hidden craft table.
pub(crate) fn prepare(out: &mut Vec<u8>, frame: u32, data: u32, job: Inputs) -> Result<()> {
    if data.checked_add(PANEL + 0x100).is_none()
        || job.base.checked_add(model::WORLD).is_none()
        || !(1..=9).contains(&job.distinct)
        || !(1..=9).contains(&job.n)
        || job.count == 0
        || job.count > MAX_STEP
    {
        return Err("分解任务超出本版范围".into());
    }
    let mut c = Craft { out, frame, job };
    // ESI = checked World, EDI = receipt, EBX = independent working table.
    // Only product ID, reserved quantity and nine visual cells (through
    // +0xf8) are used by the verified methods. No inventory UI is touched.
    c.emit(&[0x89, 0xce, 0xbf]);
    c.word(data + REPORT);
    c.emit(&[0xbb]);
    c.word(data + PANEL);
    c.emit(&[0xc7, 0x43, 8]);
    c.word(job.id);
    c.reason(1);
    let mut done = vec![];
    for (offset, want) in [
        (0x1c, job.header.first),
        (0x20, job.header.last),
        (0x2c, job.header.recipes),
        (0x30, job.header.end),
    ] {
        done.push(c.guard_word(job.world + offset, want));
    }
    done.push(c.guard_word(job.base + model::CLIENT, 0));
    c.get(job.id);
    c.emit(&[0x89, 0x07, 0x89, 0x47, 4, 0x3d]);
    c.word(job.before);
    done.push(c.branch(&[0x0f, 0x85]));
    for (i, &id) in job.returns[..job.distinct].iter().enumerate() {
        c.get(id);
        c.emit(&[
            0x89,
            0x47,
            (16 + i * 8) as u8,
            0x89,
            0x47,
            (20 + i * 8) as u8,
        ]);
    }

    let again = c.out.len();
    // Recheck identities before dereferencing an ingredient buffer again.
    c.reason(8);
    for (addr, want) in [
        (job.world_slot, job.world),
        (job.base + model::CLIENT, 0),
        (job.base + 0xe90a90, job.header.settings),
        (job.base + 0xe90e7c, job.header.config),
        (job.header.settings + 0x20, job.header.max_stock),
        (job.world + 0x1c, job.header.first),
        (job.world + 0x20, job.header.last),
        (job.world + 0x2c, job.header.recipes),
        (job.world + 0x30, job.header.end),
    ] {
        done.push(c.guard_word(addr, want));
    }
    c.emit(&[0x80, 0x3d]);
    c.word(job.header.config + 0x3c8);
    c.emit(&[u8::from(job.header.biome)]);
    done.push(c.branch(&[0x0f, 0x85]));
    // World::ChangeResourceCount clamps the *new* total even on removal.
    // The input limit was checked before submitting. Reserve enough room
    // for the worst possible draw of each resource before every piece.
    c.reason(7);
    for (i, &ceiling) in job.ceilings[..job.distinct].iter().enumerate() {
        c.emit(&[0x81, 0x7f, (20 + i * 8) as u8]);
        c.word(ceiling);
        done.push(c.branch(&[0x0f, 0x87]));
    }
    c.reason(2);
    // Check the game-selected recipe again before each reservation.
    c.emit(&[0x80, 0x3d]);
    c.word(job.address + 0x54);
    c.emit(&[0]);
    done.push(c.branch(&[0x0f, 0x85]));
    for (offset, want) in [
        (0x80, job.start),
        (0x84, job.start + job.n as u32 * 8),
        (0x98, job.id),
        (0x9c, job.output),
    ] {
        done.push(c.guard_word(job.address + offset, want));
    }
    for (n, &(id, pos)) in job.cells[..job.n].iter().enumerate() {
        let at = job.start + n as u32 * 8;
        done.push(c.guard_word(at, id));
        done.push(c.guard_word(at + 4, pos));
    }
    c.emit(&[0x6a, 0, 0x68]);
    c.word(job.id);
    c.emit(&[0x89, 0xd9]);
    c.call(version::CAN);
    c.emit(&[0x84, 0xc0]);
    done.push(c.branch(&[0x0f, 0x84]));
    c.reason(3);
    c.reserve(-1);
    done.push(c.branch(&[0x0f, 0x84]));
    c.reason(6);
    c.get(job.id);
    c.emit(&[0x89, 0x47, 4, 0x03, 0x47, 8, 0x40, 0x3b, 0x07]);
    done.push(c.branch(&[0x0f, 0x85]));
    // BackCraft receives a single reserved product. In this exact version
    // the unused dialog argument is passed through only to CanDissasembly.
    c.emit(&[0xc7, 0x43, 0x10, 1, 0, 0, 0, 0x6a, 0, 0x89, 0xd9]);
    c.call(version::BACK);
    c.emit(&[0x84, 0xc0]);
    let accepted = c.branch(&[0x0f, 0x85]);
    // All native false returns precede rewards. Undo the reservation once.
    c.reason(5);
    c.reserve(1);
    done.push(c.branch(&[0x0f, 0x84]));
    c.reason(4);
    done.push(c.branch(&[0xe9]));
    c.finish(accepted);
    c.emit(&[0xff, 0x47, 8, 0xc7, 0x47, 0x60, 0, 0, 0, 0]);
    for (i, &id) in job.returns[..job.distinct].iter().enumerate() {
        c.get(id);
        c.emit(&[
            0x89,
            0x47,
            (20 + i * 8) as u8,
            0x2b,
            0x47,
            (16 + i * 8) as u8,
            0x01,
            0x47,
            0x60,
        ]);
    }
    // Stop on a rejected or transformed reward before taking another item.
    c.emit(&[0x6b, 0x47, 8, job.per_item as u8, 0x3b, 0x47, 0x60]);
    done.push(c.branch(&[0x0f, 0x85]));
    c.emit(&[0x83, 0x7f, 8, job.count as u8, 0x0f, 0x82]);
    let next = c.out.len() + 4;
    c.word((again as i32 - next as i32) as u32);
    c.reason(0);
    for exit in done {
        c.finish(exit);
    }
    // A world change before entry has no side effects. Avoid touching an
    // unbound inventory. Valid actions always sample the final game count.
    c.emit(&[0x83, 0x7f, 0x0c, 1]);
    let stale = c.branch(&[0x0f, 0x84]);
    c.emit(&[0x83, 0x7f, 0x0c, 8]);
    let changed = c.branch(&[0x0f, 0x84]);
    c.get(job.id);
    c.emit(&[0x89, 0x47, 4]);
    c.finish(stale);
    c.finish(changed);
    c.emit(&[0xb8, 1, 0, 0, 0]);
    if c.out.len() + 96 > 0x800 {
        return Err("本次分解超过原生请求大小".into());
    }
    Ok(())
}
