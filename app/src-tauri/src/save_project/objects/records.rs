//! A count can agree even when the wrong member of a group disappeared.
//! Compare the selected and retained records as well as the anchor counts.
//! No serial or opaque marker is treated as persistent identity.
use super::{json, BTreeMap, Observation, Target, Value};
use ctw_structure::save_objects::Object;

const RECORD_MISMATCH: usize = 5;

type Key<'a> = (&'a str, i32, i32);

fn key(o: &Object) -> Key<'_> {
    (o.id.as_str(), o.col, o.row)
}

struct Index<'a> {
    groups: BTreeMap<Key<'a>, Vec<u32>>,
    serials: BTreeMap<u32, &'a Object>,
    markers: BTreeMap<u64, Option<&'a Object>>,
}

impl<'a> Index<'a> {
    fn new(table: &'a Observation) -> Self {
        let mut index = Self {
            groups: BTreeMap::new(),
            serials: BTreeMap::new(),
            markers: BTreeMap::new(),
        };
        for o in &table.objects {
            // Account for a serial reused by a moving or off-grid record too.
            index.serials.insert(o.serial, o);
            if !matches!(o.marker, 0 | u64::MAX) {
                index
                    .markers
                    .entry(o.marker)
                    .and_modify(|v| *v = None)
                    .or_insert(Some(o));
            }
            if o.on_map && !o.moving() {
                index.groups.entry(key(o)).or_default().push(o.serial);
            }
        }
        for ids in index.groups.values_mut() {
            ids.sort_unstable();
        }
        index
    }
}

fn outcome(target: &Target, pair: Option<&(Index<'_>, Index<'_>)>) -> Value {
    let mut row = json!({"id":target.id,"name":crate::save_structures::title(&target.id),
        "col":target.col,"row":target.row,"before":target.original.len(),
        "expected":target.kept.len(),"actual":null,"status":3,
        "original_serials":target.original,"kept_serials":target.kept});
    let Some((before, after)) = pair else {
        return row;
    };
    let point = (target.id.as_str(), target.col, target.row);
    let actual = after
        .groups
        .get(&point)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let mut reused = Vec::new();
    let mut elsewhere = Vec::new();
    let mut repeated = Vec::new();
    let mut changed = false;
    for &serial in &target.original {
        let Some(old) = before.serials.get(&serial) else {
            return row;
        };
        if let Some(now) = after.serials.get(&serial) {
            if key(now) != point {
                reused.push(serial);
            } else if now.marker != old.marker {
                changed = true;
            }
        }
        // Only a unique, non-sentinel original marker can supply a signal.
        // Do not expose the raw marker, even for an otherwise unique match.
        if matches!(before.markers.get(&old.marker), Some(Some(_))) {
            match after.markers.get(&old.marker) {
                Some(Some(o)) if key(o) != point => elsewhere.push(serial),
                Some(None) => repeated.push(serial),
                _ => {}
            }
        }
    }
    let flagged = !reused.is_empty() || !elsewhere.is_empty() || !repeated.is_empty();
    if flagged {
        row["record_alerts"] = json!({"reused":reused,"elsewhere":elsewhere,"repeated":repeated});
    }
    row["actual"] = json!(actual.len());
    row["status"] = json!(if actual.len() != target.kept.len()
        && actual.len() != target.original.len()
    {
        2
    } else if changed || flagged || actual != target.kept && actual != target.original {
        RECORD_MISMATCH
    } else if actual == target.kept {
        0
    } else {
        1
    });
    row
}

pub(super) fn compare(
    targets: &[Target],
    pair: Option<(&Observation, &Observation)>,
) -> Vec<Value> {
    let data = pair.map(|(a, b)| (Index::new(a), Index::new(b)));
    targets.iter().map(|t| outcome(t, data.as_ref())).collect()
}

#[cfg(test)]
mod tests;
