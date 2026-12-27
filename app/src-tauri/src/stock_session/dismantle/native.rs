//! One bounded call in the existing game-update queue. The only usable
//! arguments are produced from a validated recipe in the current world.
use super::*;
mod order;
pub(crate) use order::prepare;

const REPORT: u32 = 0x80;
const REPORT_LEN: usize = 16 + 9 * 8;
const PANEL: u32 = 0x120;
#[derive(Clone, Copy)]
pub(crate) struct Inputs {
    base: u32,
    pub(crate) world_slot: u32,
    pub(crate) world: u32,
    header: Header,
    id: u32,
    before: u32,
    count: u32,
    address: u32,
    start: u32,
    output: u32,
    per_item: u32,
    cells: [(u32, u32); 9],
    n: usize,
    returns: [u32; 9],
    ceilings: [u32; 9],
    distinct: usize,
}

impl Job<'_> {
    pub(crate) fn inputs(&self, p: &LiveProcess) -> Result<Inputs> {
        let header = self.cat.header;
        let r = &self.recipe;
        if self.world.pid != p.pid
            || !(1..=MAX_STEP).contains(&self.count)
            || self.selection.before < self.count as i32
            || !(1..=9).contains(&r.grid.len())
            || !(1..=9).contains(&r.materials.len())
            || model::returned(r.grid.len() as u32, r.count) != Some(r.per_item)
        {
            return Err("分解对象或数量已变化".into());
        }
        let mut cells = [(0, 0); 9];
        cells[..r.grid.len()].copy_from_slice(&r.grid);
        let mut returns = [0; 9];
        let mut ceilings = [0; 9];
        for (i, material) in r.materials.iter().enumerate() {
            returns[i] = material.id;
            ceilings[i] = material
                .limit
                .checked_sub(material.max)
                .ok_or("原料容量不足")?;
        }
        Ok(Inputs {
            base: p.base,
            world_slot: p.base + model::WORLD,
            world: header.world,
            header,
            id: r.id,
            before: self.selection.before as u32,
            count: self.count,
            address: r.address,
            start: r.start,
            output: r.count,
            per_item: r.per_item,
            cells,
            n: r.grid.len(),
            returns,
            ceilings,
            distinct: r.materials.len(),
        })
    }
    pub(crate) fn capture(&self, p: &LiveProcess, data: u32) {
        if let Ok(raw) = read(p, data + REPORT, REPORT_LEN) {
            let _ = self.receipt.set(raw);
        }
    }
}

// Read-only counts sampled on the game thread inside the same update.
// No fabricated reward list is used for a partial or ambiguous outcome.
pub(super) fn verify(raw: &[u8], expected: u32, requested: u32, r: &Recipe) -> Result<Value> {
    if raw.len() != REPORT_LEN || r.materials.len() > 9 || requested == 0 || requested > MAX_STEP {
        return Err("分解回执不完整".into());
    }
    let before = word(raw, 0);
    let after = word(raw, 4);
    let processed = word(raw, 8);
    let reason = word(raw, 12);
    let cause = match reason {
        0 if processed == requested => "",
        1 if processed == 0 => "库存或配方已变化，未扣减",
        2 => "游戏禁止分解此物品",
        3 => "游戏未接受下一件库存扣减",
        4 => "游戏拒绝分解，已归还最后一件",
        5 => return Err("游戏拒绝分解，最后一件的归还未确认".into()),
        6 => return Err("成品与材料的数量变化不一致".into()),
        7 => "材料库存空间不足，已在扣减下一件前停止",
        8 => "世界或分解环境已变化，已停止",
        _ => return Err("分解处理状态无效".into()),
    };
    if (before != expected && reason != 1)
        || processed > requested
        || before.checked_sub(processed) != Some(after)
        || (reason != 0 && processed >= requested)
    {
        return Err("分解前后成品数量不符".into());
    }
    let mut total = 0;
    let mut received = Vec::new();
    for (n, m) in r.materials.iter().enumerate() {
        let a = word(raw, 16 + n * 8);
        let b = word(raw, 20 + n * 8);
        let qty = b.checked_sub(a).ok_or("返还材料数量异常")?;
        if qty < m.min * processed || qty > m.max * processed || b > m.limit {
            return Err(format!("{} 的实际返还数量超出原版规则", m.name_en));
        }
        if qty != 0 {
            received.push(json!({"name_en":m.name_en,"qty":qty,"before":a,"after":b}));
        }
        total += qty;
    }
    if total != processed * r.per_item {
        return Err("实际返还总数不符".into());
    }
    Ok(
        json!({"status":if reason==0{"applied"}else{"stopped"},"verified":true,
        "before":before,"after":after,"processed":processed,"returned":received,"reason":cause}),
    )
}
