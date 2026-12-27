//! Two independently located serial cursors. A matching integer elsewhere
//! can veto a reservation, but can never become a write location.
use super::{Cursor, Result, World};

const BAD: &str = "世界文件头与对象表的编号计数不一致，仍可保留布局";

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Counter {
    head: usize,
    tail: usize,
    pub next: u32,
}

impl Counter {
    pub fn read(raw: &[u8], world: &World, inventory_at: usize) -> Result<Self> {
        let (w, h) = (world.map.width, world.map.height);
        let header = raw.get(..inventory_at.min(65536)).ok_or(BAD)?;
        let mut dimensions = [0u8; 8];
        dimensions[..4].copy_from_slice(&(w as u32).to_le_bytes());
        dimensions[4..].copy_from_slice(&(h as u32).to_le_bytes());
        let mut hits = header
            .windows(8)
            .enumerate()
            .filter_map(|(i, b)| (b == dimensions).then_some(i + 8));
        let mut c = Cursor {
            data: header,
            pos: hits.next().ok_or(BAD)?,
        };
        if hits.next().is_some() {
            return Err(BAD);
        }
        // Two arrays of horizontal limits, one pair per map row. Neither
        // array is an offset or a world identifier.
        let left = c.take(h * 4)?;
        let right = c.take(h * 4)?;
        for (l, r) in left.chunks_exact(4).zip(right.chunks_exact(4)) {
            let x = u32::from_le_bytes(l.try_into().unwrap());
            let y = u32::from_le_bytes(r.try_into().unwrap());
            if x > y || y as usize >= w {
                return Err(BAD);
            }
        }
        let head = c.pos;
        let next = c.number()?;
        let allocation = &world.tail.allocation;
        if allocation.next != next || next == 0 || allocation.offset <= world.table.bytes.end {
            return Err(BAD);
        }
        if allocation.largest_global >= next
            || world.obs.objects.iter().any(|o| o.serial >= next)
            || world.tail.residents.iter().any(|o| o.serial >= next)
        {
            return Err("已有世界对象或居民的序号达到或超过计数，不能为副本分配新编号");
        }
        Ok(Self {
            head,
            tail: allocation.offset,
            next,
        })
    }

    pub fn reserve(&self, raw: &[u8], n: usize) -> Result<u32> {
        let bound = self
            .next
            .checked_add(u32::try_from(n).map_err(|_| BAD)?)
            .filter(|&x| x > self.next && x < i32::MAX as u32)
            .ok_or("新增对象的编号超出范围")?;
        // Include the new cursor. A match inside opaque data also blocks
        // publication, without assuming the match is necessarily a link.
        for (i, bytes) in raw.windows(4).enumerate() {
            let value = u32::from_le_bytes(bytes.try_into().unwrap());
            if (self.next..=bound).contains(&value) && i != self.head && i != self.tail {
                return Err("新增编号范围在其他记录中也出现，不能排除引用");
            }
        }
        Ok(bound)
    }

    pub fn set(&self, bytes: &mut [u8], shift: usize, value: u32) -> Result<()> {
        for i in [self.head, self.tail.checked_add(shift).ok_or(BAD)?] {
            let old = bytes.get_mut(i..i + 4).ok_or(BAD)?;
            if old != self.next.to_le_bytes() {
                return Err(BAD);
            }
            old.copy_from_slice(&value.to_le_bytes());
        }
        Ok(())
    }

    pub fn verify(&self, after: &Self, next: u32, shift: usize) -> Result<()> {
        if self.head != after.head || self.tail + shift != after.tail || after.next != next {
            return Err(BAD);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_reservation_and_two_owned_writes_only() {
        let mut buf = vec![0; 96];
        let count = Counter {
            head: 11,
            tail: 72,
            next: 123456,
        };
        for i in [11, 72] {
            buf[i..i + 4].copy_from_slice(&count.next.to_le_bytes());
        }
        assert_eq!(count.reserve(&buf, 4).unwrap(), 123460);
        for n in [123456_u32, 123458, 123460] {
            buf[36..40].copy_from_slice(&n.to_le_bytes());
            assert!(count.reserve(&buf, 4).is_err());
        }
        let mut expanded = buf[..64].to_vec();
        expanded.extend_from_slice(&[0; 5]);
        expanded.extend_from_slice(&buf[64..]);
        count.set(&mut expanded, 5, 123461).unwrap();
        assert_eq!(expanded[36..40], 123460_u32.to_le_bytes());
        assert_eq!(expanded[11..15], expanded[77..81]);
        assert_eq!(expanded[77..81], 123461_u32.to_le_bytes());
        assert!(count.set(&mut expanded, 5, 123462).is_err());
        assert!(count.reserve(&buf, usize::MAX).is_err());
    }
}
