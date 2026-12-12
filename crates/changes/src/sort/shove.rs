/// The gap upstream leaves between accounts, groups and categories (server/db/sort.ts).
pub(crate) const SORT_INCREMENT: f64 = 16384.0;

/// One row of an ordered list.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ordered {
    pub id: String,
    pub sort_order: f64,
}

/// Where a row goes, and the rows that must move up to make room.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shoved {
    pub updates: Vec<(String, f64)>,
    pub sort_order: f64,
}

/// Upstream's `shoveSortOrders`: the place just before `target` in `items` (sorted ascending),
/// or after the last when `target` is none or not listed. When the gap below the target is two
/// or less, the target and the rows after it are moved up until a gap opens. The new place
/// is computed from the list as it was, as upstream computes it.
pub(crate) fn shove(items: &[Ordered], target: Option<&str>) -> Shoved {
    let at = target.and_then(|target| items.iter().position(|item| item.id == target));
    let Some(at) = at else {
        let sort_order = items
            .last()
            .map_or(SORT_INCREMENT, |last| last.sort_order + SORT_INCREMENT);
        return Shoved {
            updates: Vec::new(),
            sort_order,
        };
    };
    let below = at.checked_sub(1).map(|index| items[index].sort_order);
    let above = items[at].sort_order;
    let mut updates = Vec::new();
    if above - below.unwrap_or(0.0) <= 2.0 {
        let mut order = above.floor() + SORT_INCREMENT;
        for item in &items[at..] {
            if order <= item.sort_order {
                break;
            }
            updates.push((item.id.clone(), order));
            order += SORT_INCREMENT;
        }
    }
    let sort_order = match below {
        None => above / 2.0,
        Some(below) => (below + above) / 2.0,
    };
    Shoved {
        updates,
        sort_order,
    }
}
