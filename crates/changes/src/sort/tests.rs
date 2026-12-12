use super::{Ordered, SORT_INCREMENT, shove};

fn items(orders: &[f64]) -> Vec<Ordered> {
    let item = |(index, sort_order): (usize, &f64)| Ordered {
        id: format!("i{index}"),
        sort_order: *sort_order,
    };
    orders.iter().enumerate().map(item).collect()
}

#[test]
fn without_a_target_the_row_goes_last() {
    assert_eq!(shove(&[], None).sort_order, SORT_INCREMENT);
    let list = items(&[16384.0, 32768.0]);
    assert_eq!(shove(&list, None).sort_order, 49152.0);
    assert_eq!(shove(&list, Some("missing")).sort_order, 49152.0);
}

#[test]
fn before_a_target_the_row_takes_the_midpoint() {
    let list = items(&[16384.0, 32768.0]);
    let first = shove(&list, Some("i0"));
    assert_eq!((first.sort_order, first.updates.len()), (8192.0, 0));
    assert_eq!(shove(&list, Some("i1")).sort_order, 24576.0);
}

#[test]
fn a_closed_gap_shoves_the_target_and_what_follows() {
    let list = items(&[1.0, 2.0, 16386.0, 50000.0]);
    let shoved = shove(&list, Some("i1"));
    let ids: Vec<&str> = shoved.updates.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["i1", "i2"]);
    assert_eq!(shoved.updates[0].1, 2.0 + SORT_INCREMENT);
    assert_eq!(shoved.updates[1].1, 2.0 + 2.0 * SORT_INCREMENT);
    // The place comes from the list before the shove, as upstream computes it.
    assert_eq!(shoved.sort_order, 1.5);
}
