//! All quantity paths use the same preflight, readback and verified rollback.
use super::{item_qty_offsets as q, Game, ItemQuantityChange, MemorySource};
use std::collections::HashSet;

const MAX: i32 = 99_999;
type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy)]
struct Entry {
    slot: u32,
    keys: [i32; 2],
    before: i32,
    after: i32,
}

impl<M: MemorySource> Game<'_, M> {
    fn quantity_offsets(&self) -> (u32, u32, u32, u32) {
        if self.reads.steam.is_some() {
            (
                q::DEC1,
                self.reads.count_key,
                self.reads.count_key.wrapping_add(4),
                self.reads.count_key.wrapping_add(8),
            )
        } else {
            (q::DEC1, q::ENC1, q::DEC2, q::ENC2)
        }
    }

    /// Verify a previously scanned selection against the active table. Lock
    /// ticks check only the selected rows, including zero-quantity rows.
    pub fn inventory_counts(
        &self,
        first: u32,
        count: usize,
        rows: &[&super::Item],
    ) -> Result<Vec<i32>> {
        use super::{item_offsets as it, offsets};
        if self
            .mem
            .read_build()
            .is_some_and(|build| !ctw_memory::supports_steam_write(Some(build)))
            || !(1..=it::MAX_SLOTS as usize).contains(&count)
            || rows.len() > count
            || !super::valid_runtime_pointer(first as i32)
        {
            return Err("库存目录不完整或当前构建只读".into());
        }
        // Match read_items exactly. A Steam record is larger than the
        // original format, and its registry is owned by a different world slot.
        let stride = self.reads.resource_size;
        let byte_count = (count as u32)
            .checked_mul(stride)
            .filter(|_| stride >= self.quantity_offsets().3.saturating_add(4))
            .ok_or("库存目录长度无效")?;
        let end = first
            .checked_add(byte_count)
            .filter(|v| super::valid_runtime_pointer(*v as i32))
            .ok_or("库存目录长度无效")?;
        let root = self
            .base
            .checked_add(self.reads.world)
            .ok_or("缺少资源目录")?;
        let owner = self
            .read_item_word(root)
            .filter(|v| super::valid_runtime_pointer(*v))
            .ok_or("缺少资源目录")?;
        let current = || {
            self.read_item_word(root) == Some(owner)
                && self.read_item_word(owner as u32 + it::ARR_START) == Some(first as i32)
                && self.read_item_word(owner as u32 + it::ARR_END) == Some(end as i32)
        };
        if !current() {
            return Err("物品目录已更换".into());
        }
        let mut values = Vec::with_capacity(rows.len());
        for item in rows {
            if item.table.start != first
                || item.table.count as usize != count
                || item.table.stride != stride
                || item.table.slot(item.index) != Some(item.slot)
                || self.read_item_word(item.slot + it::RESOURCE_ID) != Some(item.index)
                || self.resource_name(item.slot) != item.name_en
            {
                return Err(format!("物品 {} 的位置或标识已变化", item.name_en));
            }
            let n = self.quantity_entry(item.slot, None, 0, MAX)?.before;
            if item.name_en.eq_ignore_ascii_case("money") {
                let same_money = self.money_record() == Some((item.slot, n as u32));
                let legacy = self.reads.steam.is_none()
                    && self.gp().and_then(|p| p.checked_add(offsets::V1_GOLD_ENC))
                        != Some(item.slot + self.quantity_offsets().1);
                if !same_money || legacy {
                    return Err("金币与库存的来源或余额不一致".into());
                }
            }
            values.push(n);
        }
        if !current() {
            return Err("物品目录读取期间发生变化".into());
        }
        Ok(values)
    }

    fn quantity_entry(
        &self,
        slot: u32,
        expected: Option<i32>,
        after: i32,
        limit: i32,
    ) -> Result<Entry> {
        let (dec1, enc1, dec2, enc2) = self.quantity_offsets();
        if slot == 0 || slot.checked_add(enc2 + 3).is_none() || !(0..=limit).contains(&after) {
            return Err("库存槽或目标数量超出范围".into());
        }
        let word = |offset| self.read_i32(slot + offset).ok_or("物品数量或校验字段缺失");
        let keys = [word(enc1)?, word(enc2)?];
        let before = word(dec1)? ^ keys[0];
        if before != word(dec2)? ^ keys[1] {
            return Err("物品数量双副本不一致，请重新扫描".into());
        }
        if !(0..=limit).contains(&before) || expected.is_some_and(|n| n != before) {
            return Err("原数量超出可恢复范围或已变化，请重新读取".into());
        }
        Ok(Entry {
            slot,
            keys,
            before,
            after,
        })
    }

    fn matches_quantity(&self, row: &Entry, qty: i32) -> bool {
        let (dec1, enc1, dec2, enc2) = self.quantity_offsets();
        [dec1, dec2]
            .into_iter()
            .zip([enc1, enc2])
            .zip(row.keys)
            .all(|((value, key), k)| {
                self.read_i32(row.slot + key) == Some(k)
                    && self.read_i32(row.slot + value) == Some(k ^ qty)
            })
    }

    fn apply_quantities(&mut self, rows: &[Entry]) -> Result<Vec<(i32, i32)>> {
        if self
            .mem
            .read_build()
            .is_some_and(|build| !ctw_memory::supports_steam_write(Some(build)))
        {
            return Err("当前构建仅支持读取库存".into());
        }
        let mut attempted = Vec::new();
        let result = (|| -> Result<()> {
            for row in rows {
                if row.before == row.after {
                    continue;
                }
                if !self.matches_quantity(row, row.before) {
                    return Err("提交前库存或校验字段已变化".into());
                }
                attempted.push(row);
                let (dec1, _, dec2, _) = self.quantity_offsets();
                for (offset, key) in [dec1, dec2].into_iter().zip(row.keys) {
                    self.mem
                        .write(row.slot + offset, &(key ^ row.after).to_le_bytes())
                        .map_err(|error| format!("库存数量提交失败：{error}"))?;
                }
            }
            if rows.iter().any(|r| !self.matches_quantity(r, r.after)) {
                return Err("库存双副本读回不符".into());
            }
            Ok(())
        })();
        if let Err(reason) = result {
            for row in attempted.iter().rev() {
                let (dec1, enc1, dec2, enc2) = self.quantity_offsets();
                for ((offset, koff), key) in [(dec2, enc2), (dec1, enc1)]
                    .into_iter()
                    .zip(row.keys.into_iter().rev())
                {
                    // Never restore through a replaced quantity record.
                    if self.read_i32(row.slot + koff) == Some(key) {
                        let _ = self
                            .mem
                            .write(row.slot + offset, &(key ^ row.before).to_le_bytes());
                    }
                }
            }
            let unverified = rows
                .iter()
                .filter(|r| !self.matches_quantity(r, r.before))
                .count();
            return Err(if unverified == 0 {
                format!("{reason}，已复核原数量")
            } else {
                format!("{reason}，有 {unverified} 项无法确认已恢复，请刷新核对")
            });
        }
        Ok(rows.iter().map(|r| (r.before, r.after)).collect())
    }

    // Only the separately identified money slot accepts the larger balance range.
    pub(super) fn update_quantity(
        &mut self,
        slot: u32,
        qty: i32,
        expected: Option<i32>,
    ) -> Result<(i32, i32)> {
        let row = self.quantity_entry(slot, expected, qty, 2_000_000_000)?;
        self.apply_quantities(&[row])?;
        Ok((row.before, row.after))
    }

    pub fn write_item_quantity(&mut self, slot: u32, qty: i32) -> Result<(i32, i32)> {
        let row = self.quantity_entry(slot, None, qty, MAX)?;
        self.apply_quantities(&[row])?;
        Ok((row.before, row.after))
    }

    fn batch_quantities(
        &mut self,
        changes: impl Iterator<Item = (u32, Option<i32>, i32)>,
    ) -> Result<Vec<(i32, i32)>> {
        let mut slots = HashSet::new();
        let mut rows = Vec::new();
        for (slot, expected, qty) in changes {
            if !slots.insert(slot) {
                return Err("批量物品包含重复槽位".into());
            }
            rows.push(self.quantity_entry(slot, expected, qty, MAX)?);
        }
        self.apply_quantities(&rows)
    }

    pub fn write_item_quantities_atomic(
        &mut self,
        changes: &[(u32, i32)],
    ) -> Result<Vec<(i32, i32)>> {
        self.batch_quantities(changes.iter().map(|&(slot, n)| (slot, None, n)))
    }

    /// (slot, original quantity from the confirmed scan, requested quantity).
    pub fn write_item_quantities_checked(
        &mut self,
        changes: &[(u32, i32, i32)],
    ) -> Result<Vec<(i32, i32)>> {
        self.batch_quantities(
            changes
                .iter()
                .map(|&(slot, before, n)| (slot, Some(before), n)),
        )
    }

    pub fn set_all_item_quantities(
        &mut self,
        exe_path: Option<&str>,
        qty: i32,
    ) -> Result<(usize, usize)> {
        self.set_all_item_quantities_detailed(exe_path, qty)
            .map(|(_, written, skipped)| (written, skipped))
    }

    pub fn set_all_item_quantities_detailed(
        &mut self,
        exe_path: Option<&str>,
        qty: i32,
    ) -> Result<(Vec<ItemQuantityChange>, usize, usize)> {
        if !(0..=MAX).contains(&qty) {
            return Err("数量必须在 0 到 99999 之间".into());
        }
        let items = self.read_items(exe_path)?;
        let mut changes = Vec::new();
        let mut rows = Vec::new();
        let mut names = HashSet::new();
        for item in &items {
            if !names.insert(item.name_en.to_ascii_lowercase()) {
                return Err("库存标识重复，无法核对全库".into());
            }
            if let Ok(row) = self.quantity_entry(item.slot, Some(item.qty), qty, MAX) {
                rows.push(row);
                if row.before != row.after {
                    changes.push(ItemQuantityChange {
                        name_en: item.name_en.clone(),
                        before: row.before,
                        after: row.after,
                    });
                }
            }
        }
        if rows.is_empty() {
            return Err("没有可核对的物品槽位".into());
        }
        self.apply_quantities(&rows)?;
        Ok((
            changes,
            rows.len(),
            items[0].table.count as usize - rows.len(),
        ))
    }
}

#[cfg(test)]
mod tests;
