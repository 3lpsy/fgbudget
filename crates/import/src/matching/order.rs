use std::cmp::Ordering;

// Upstream's comparator never answers "equal": anything not farther sorts first.
fn compare(a: u64, b: u64) -> Ordering {
    if a > b {
        Ordering::Greater
    } else {
        Ordering::Less
    }
}

/// The length of the run V8's sort finds at the start, which it reverses when it descends.
fn make_run(items: &mut [(u64, usize)]) -> usize {
    if items.len() < 2 {
        return items.len();
    }
    let descending = compare(items[1].0, items[0].0) == Ordering::Less;
    let mut length = 2;
    while length < items.len() {
        let falls = compare(items[length].0, items[length - 1].0) == Ordering::Less;
        if falls != descending {
            break;
        }
        length += 1;
    }
    if descending {
        items[..length].reverse();
    }
    length
}

/// Orders candidates by distance the way `Array.prototype.sort` does in V8 with upstream's
/// comparator, so candidates at the same distance come out in the order a V8 client gives them.
/// Each item is `(distance, index)`. Exact below 64 items, where V8 sorts in one run.
pub(crate) fn sort_by_distance(items: &mut [(u64, usize)]) {
    let sorted = make_run(items);
    for next in sorted..items.len() {
        let pivot = items[next];
        let (mut left, mut right) = (0, next);
        while left < right {
            let middle = left + (right - left) / 2;
            if compare(pivot.0, items[middle].0) == Ordering::Less {
                right = middle;
            } else {
                left = middle + 1;
            }
        }
        items.copy_within(left..next, left + 1);
        items[left] = pivot;
    }
}
