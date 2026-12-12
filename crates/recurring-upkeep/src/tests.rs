use std::collections::BTreeSet;

use fgbudget_notices::codes;

use crate::memory::FlagMemory;

fn keys(all: &[&str]) -> BTreeSet<String> {
    all.iter().map(|key| (*key).to_owned()).collect()
}

#[test]
fn a_flag_files_a_notice_when_it_first_shows_and_not_while_it_stands() {
    let memory = FlagMemory::default();
    assert!(memory.fresh("file-a", keys(&["up:item-1:tx-1"])).is_empty());
    assert!(memory.fresh("file-a", keys(&["up:item-1:tx-1"])).is_empty());
    let fresh = memory.fresh(
        "file-a",
        keys(&["up:item-1:tx-1", "up:item-2:tx-9", "missed:item-3:20261105"]),
    );
    assert_eq!(
        fresh,
        vec![codes::RECURRING_MISSED, codes::RECURRING_PRICE_UP]
    );
    // The next rise of the same item is a new charge, so a new key.
    let again = memory.fresh("file-a", keys(&["up:item-1:tx-2"]));
    assert_eq!(again, vec![codes::RECURRING_PRICE_UP]);
}

#[test]
fn each_budget_is_remembered_apart() {
    let memory = FlagMemory::default();
    assert!(memory.fresh("file-a", keys(&[])).is_empty());
    assert!(
        memory
            .fresh("file-b", keys(&["twice:item-1:tx-1"]))
            .is_empty()
    );
    let fresh = memory.fresh("file-a", keys(&["twice:item-1:tx-1"]));
    assert_eq!(fresh, vec![codes::RECURRING_CHARGED_TWICE]);
}
