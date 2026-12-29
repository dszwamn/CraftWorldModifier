//! A mod can leave holes in the resource vector. Its physical ID and bounds
//! must survive filtering, sorting, preview, lock polling and undo.
use super::{item_offsets, Item};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemTable {
    pub start: u32,
    pub count: u32,
    pub stride: u32,
}
impl ItemTable {
    pub fn slot(&self, index: i32) -> Option<u32> {
        let i = u32::try_from(index).ok()?;
        if i >= self.count || self.count > item_offsets::MAX_SLOTS || self.stride == 0 {
            return None;
        }
        self.start.checked_add(i.checked_mul(self.stride)?)
    }
}

/// For validated rows in scan order, never a compacted ordinal or UI order.
pub fn item_by_index(items: &[Item], id: i32) -> Option<&Item> {
    let row = items.get(items.binary_search_by_key(&id, |i| i.index).ok()?)?;
    (row.table.slot(id) == Some(row.slot)).then_some(row)
}

#[derive(Debug)]
pub struct InventoryRead {
    pub table: ItemTable,
    pub items: Vec<Item>,
    pub invalid_name: usize,
    pub invalid_index: usize,
    pub unreadable_quantity: usize,
    pub duplicate_name: usize,
    pub examples: Vec<u32>,
}
impl InventoryRead {
    pub(super) fn new(table: ItemTable) -> Self {
        Self {
            items: Vec::with_capacity(table.count as usize),
            table,
            invalid_name: 0,
            invalid_index: 0,
            unreadable_quantity: 0,
            duplicate_name: 0,
            examples: Vec::new(),
        }
    }
    pub fn skipped(&self) -> usize {
        self.table.count as usize - self.items.len()
    }
    pub(super) fn note(&mut self, index: u32) {
        if self.examples.len() < 6 {
            self.examples.push(index);
        }
    }
    pub(super) fn finish(
        mut self,
        conflicts: &HashSet<String>,
        steam: bool,
    ) -> Result<Self, String> {
        if !conflicts.is_empty() {
            self.items.retain(|item| {
                if !conflicts.contains(&item.name_en.to_ascii_lowercase()) {
                    return true;
                }
                self.duplicate_name += 1;
                if self.examples.len() < 6 {
                    self.examples.push(item.index as u32);
                }
                false
            });
        }
        self.examples.sort_unstable();
        let count = self.table.count as usize;
        // Isolated invalid rows are not a bad table. A majority of mismatched
        // physical IDs, on the other hand, no longer substantiates the layout.
        if steam && (self.items.is_empty() || self.invalid_index > count / 2) {
            return Err(format!(
                "资源表无法可靠识别（{} / {count} 条，编号异常 {}，名称异常 {}，同名 {}，数量不可读 {}），请等待载入完成后刷新",
                self.items.len(), self.invalid_index, self.invalid_name, self.duplicate_name, self.unreadable_quantity
            ));
        }
        Ok(self)
    }
}

// Decode the entire declared string. Removing bytes or trimming an invalid
// name would alias a real resource, e.g. an invalid byte followed by "money".
pub(super) fn decode_item_id(raw: &[u8]) -> String {
    let Ok(id) = std::str::from_utf8(raw) else {
        return String::new();
    };
    if id.is_empty()
        || id.len() > item_offsets::MAX_ID_BYTES
        || !id.chars().any(char::is_alphanumeric)
        || !id
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
        || id.contains("..")
        || id.eq_ignore_ascii_case("__proto__")
    {
        return String::new();
    }
    id.to_lowercase()
}
