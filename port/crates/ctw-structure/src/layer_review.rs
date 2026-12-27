//! Diagnostic comparisons for disturbed rooms. The drawing distinguishes
//! missing or changed layers from extras. It carries no material IDs, edit
//! steps, ownership flag or authority to act as a successful check_layers.
use crate::template::Template;
use std::collections::BTreeMap;

type Tile = (u16, u16);
const EMPTY: u16 = u16::MAX;

#[derive(Debug, PartialEq, Eq)]
pub struct Difference {
    pub col: usize,
    pub row: usize,
    pub inner: bool,
    pub expected: u16,       // template ID
    pub actual: Option<u16>, // world ID
}

#[derive(Debug, PartialEq, Eq)]
pub struct Comparison {
    pub total: usize,
    pub differences: Vec<Difference>,
    /// Two characters per cell, front then inner. '+' matched, '!' missing
    /// or changed, '~' other material, '.' empty and outside the template.
    pub drawing: Vec<String>,
    pub shared_extras: usize,
    pub gap_extras: usize,
}

impl Comparison {
    pub fn matched(&self) -> usize {
        self.total - self.differences.len()
    }
    pub fn close(&self) -> bool {
        // This threshold is only for surfacing a short diagnostic list.
        self.matched() >= 50
            && self.differences.len() <= 8
            && self.matched() * 100 >= self.total * 95
    }
}

pub(crate) fn compare(
    map: &[Tile],
    width: usize,
    bounds: [usize; 4],
    cells: impl IntoIterator<Item = (usize, usize, Tile)>,
    ids: &BTreeMap<u16, u16>,
) -> Option<Comparison> {
    let [x, y, w, h] = bounds;
    if width == 0
        || map.len() % width != 0
        || !(1..=400).contains(&w)
        || !(1..=400).contains(&h)
        || x.checked_add(w)? > width
        || y.checked_add(h)? > map.len() / width
    {
        return None;
    }
    let mut review = Comparison {
        total: 0,
        differences: Vec::new(),
        drawing: Vec::new(),
        shared_extras: 0,
        gap_extras: 0,
    };
    let mut marks = vec![[b'.'; 2]; w * h];
    let mut edges = [false; 4];
    for (dx, dy, (a, b)) in cells {
        if dx >= w || dy >= h || (a, b) == (EMPTY, EMPTY) || marks[dy * w + dx] != [b'.'; 2] {
            return None;
        }
        edges[0] |= dx == 0;
        edges[1] |= dy == 0;
        edges[2] |= dx == w - 1;
        edges[3] |= dy == h - 1;
        let (col, row) = (x + dx, y + dy);
        let (front, inner) = map[row * width + col];
        for (is_inner, expected, actual) in [(false, a, front), (true, b, inner)] {
            if expected == EMPTY {
                continue;
            }
            review.total += 1;
            let entry = &mut marks[dy * w + dx][is_inner as usize];
            if actual == EMPTY || ids.get(&expected) != Some(&actual) {
                *entry = b'!';
                review.differences.push(Difference {
                    col,
                    row,
                    inner: is_inner,
                    expected,
                    actual: (actual != EMPTY).then_some(actual),
                });
                if review.differences.len() > 8 {
                    return None;
                }
            } else {
                *entry = b'+';
            }
        }
    }
    if !edges.iter().all(|v| *v) || !review.close() {
        return None;
    }
    for (dy, row) in marks.chunks_exact(w).enumerate() {
        let mut line = String::with_capacity(w * 2);
        for (dx, pair) in row.iter().enumerate() {
            let (front, inner) = map[(y + dy) * width + x + dx];
            for (side, value) in [front, inner].into_iter().enumerate() {
                let mut ch = pair[side];
                if ch == b'.' && value != EMPTY {
                    ch = b'~';
                    if pair[1 - side] != b'.' {
                        review.shared_extras += 1;
                    } else {
                        review.gap_extras += 1;
                    }
                }
                line.push(ch as char);
            }
        }
        review.drawing.push(line);
    }
    Some(review)
}

impl Template {
    pub fn compare_fixed(
        &self,
        map: &[Tile],
        width: usize,
        bounds: [usize; 4],
        ids: &BTreeMap<u16, u16>,
    ) -> Option<Comparison> {
        let [left, top, right, bottom] = self.grid.bounds;
        if bounds[2..] != [(right - left + 1) as usize, (bottom - top + 1) as usize] {
            return None;
        }
        let cells = self.cells.iter().map(|&(i, a, b)| {
            (
                (i % self.grid.width - left) as usize,
                (i / self.grid.width - top) as usize,
                (a.unwrap_or(EMPTY), b.unwrap_or(EMPTY)),
            )
        });
        compare(map, width, bounds, cells, ids)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compares_only_contributing_layers_and_retains_missing_or_changed_materials() {
        let mut map = vec![(9, 12); 100];
        let ids = BTreeMap::from([(4, 9), (6, 12)]);
        let cells: Vec<_> = (0..100)
            .map(|n| (n % 10, n / 10, (4, if n == 7 { 6 } else { EMPTY })))
            .collect();
        map[7] = (8, EMPTY);
        let result = compare(&map, 10, [0, 0, 10, 10], cells.clone(), &ids).unwrap();
        assert_eq!(result.matched(), 99);
        assert_eq!(result.drawing[0], "+~+~+~+~+~+~+~!!+~+~");
        assert_eq!((result.shared_extras, result.gap_extras), (99, 0));
        assert_eq!(
            result.differences,
            vec![
                Difference {
                    col: 7,
                    row: 0,
                    inner: false,
                    expected: 4,
                    actual: Some(8)
                },
                Difference {
                    col: 7,
                    row: 0,
                    inner: true,
                    expected: 6,
                    actual: None
                }
            ]
        );
        assert!(compare(
            &map,
            10,
            [0, 0, 10, 10],
            cells.iter().copied().chain([cells[0]]),
            &ids
        )
        .is_none());
        assert!(compare(&map, 10, [0, 0, 10, 10], cells[..89].iter().copied(), &ids).is_none());
        assert!(compare(&map, 10, [1, 0, 10, 10], cells.clone(), &ids).is_none());
        map[32..37].fill((10, 12));
        assert!(compare(&map, 10, [0, 0, 10, 10], cells, &ids).is_none());
    }

    #[test]
    fn diagnostic_drawing_distinguishes_holes_opposite_layers_and_replacements() {
        let mut map = vec![(EMPTY, EMPTY); 15 * 9];
        let mut cells = Vec::new();
        for row in 0..6 {
            for col in 0..10 {
                let index = (2 + row) * 15 + 3 + col;
                map[index] = (74, 75);
                match (col, row) {
                    (0, 0) => cells.push((col, row, (EMPTY, 2))),
                    (1, 0) => (),
                    (2, 0) => {
                        map[index] = (EMPTY, 74);
                        cells.push((col, row, (1, 2)));
                    }
                    (3, 0) => map[index] = (EMPTY, EMPTY),
                    (4, 0) => {
                        map[index] = (74, EMPTY);
                        cells.push((col, row, (1, EMPTY)));
                    }
                    _ => cells.push((col, row, (1, 2))),
                }
            }
        }
        let result = compare(
            &map,
            15,
            [3, 2, 10, 6],
            cells,
            &BTreeMap::from([(1, 74), (2, 75)]),
        )
        .unwrap();
        assert_eq!(result.drawing.len(), 6);
        assert_eq!(result.drawing[0], "~+~~!!..+.++++++++++");
        assert!(result.drawing[1..].iter().all(|r| r == &"+".repeat(20)));
        assert_eq!((result.matched(), result.total), (112, 114));
        assert_eq!((result.shared_extras, result.gap_extras), (1, 2));
        assert_eq!(result.differences[0].actual, None);
        assert_eq!(result.differences[1].actual, Some(74));
    }

    #[test]
    fn empty_small_or_unmapped_samples_do_not_make_candidates() {
        let map = vec![(12, EMPTY); 50];
        let cells: Vec<_> = (0..50).map(|x| (x, 0, (4, EMPTY))).collect();
        let ids = BTreeMap::from([(4, 12)]);
        assert!(compare(&map, 50, [0, 0, 50, 1], cells.clone(), &ids).is_some());
        assert!(compare(&map, 50, [0, 0, 49, 1], cells[..49].iter().copied(), &ids).is_none());
        assert!(compare(&map, 50, [0, 0, 50, 1], cells.clone(), &BTreeMap::new()).is_none());
        assert!(compare(&map, 50, [0, 0, 50, 1], [], &ids).is_none());
    }
}
