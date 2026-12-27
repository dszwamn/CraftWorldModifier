use super::{behaviours, transform, word, Cursor, Result, Transform};

/// A creature has a variable action prefix. Its transform must have the
/// observed pivot AND lead via the exact behaviour count to the typed end.
/// An incidental pair of floats or a malformed link cannot act as a match.
fn unique_transform(
    raw: &[u8],
    start: usize,
    stop: usize,
) -> Result<(Transform, usize, Vec<usize>)> {
    let bad = "生物变换或行为记录无法唯一定位";
    let search = raw.get(start..stop).ok_or(bad)?;
    if search.len() > 256 * 1024 {
        return Err(bad);
    }
    let mut found = None;
    let mut budget = 128;
    for (i, bytes) in search.windows(8).enumerate() {
        if i < 16 || bytes != [0, 0, 0, 63, 0, 0, 0, 63] {
            continue;
        }
        budget -= 1;
        if budget == 0 {
            return Err(bad);
        }
        let mut c = Cursor {
            data: &raw[..stop],
            pos: start + i - 16,
        };
        let mut links = Vec::new();
        let Ok(record) = transform(&mut c, true) else {
            continue;
        };
        if behaviours(&mut c, stop, &mut links).is_err() {
            continue;
        }
        if found.replace((record, start + i - 16, links)).is_some() {
            return Err(bad);
        }
    }
    found.ok_or(bad)
}

pub(super) fn read(c: &mut Cursor<'_>, links: &mut Vec<usize>) -> Result<usize> {
    visit(c, links, |_, _, _| Ok(()))
}

pub(super) fn visit(
    c: &mut Cursor<'_>,
    links: &mut Vec<usize>,
    mut record: impl FnMut(&str, &Transform, std::ops::Range<usize>) -> Result<()>,
) -> Result<usize> {
    let n = c.count(100_000)?;
    if n == 0 {
        return Err("缺少可核验的生物表");
    }
    for _ in 0..n {
        links.push(c.pos);
        let outer = c.record_end(80)?;
        let typed = c.pos;
        let id = c.name(false, false)?;
        let end = match id {
            "pirate_skeleton_1" | "pirate_skeleton_2"
                if c.data[outer - 1] == 0 && word(c.data, outer - 5)? == outer - 1 =>
            {
                outer - 1
            }
            _ => outer,
        };
        let stop = end - 11;
        let flags = &c.data[stop..stop + 3];
        if (flags != [1, 1, 0] && flags != [0, 0, 0])
            || word(c.data, end - 8)? != 25
            || word(c.data, end - 4)? != end
        {
            return Err("生物记录尾部和外部边界不一致");
        }
        let (position, at, offsets) = unique_transform(c.data, c.pos, stop)?;
        record(id, &position, typed..at)?;
        links.extend(offsets);
        links.push(end - 4);
        c.pos = outer;
    }
    Ok(n)
}
