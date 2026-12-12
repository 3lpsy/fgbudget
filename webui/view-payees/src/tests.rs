use fgbudget_webui_model::Payee;

use crate::sift::{matching, name_problem, usage};

fn payee(id: &str, name: &str, count: u32, last: Option<&str>, rule: Option<&str>) -> Payee {
    Payee {
        id: id.into(),
        name: name.into(),
        transaction_count: count,
        last_used: last.map(|date| date.parse().unwrap()),
        rule_category_name: rule.map(str::to_owned),
    }
}

#[test]
fn payees_are_found_by_any_part_of_the_name_and_described_by_their_use() {
    let payees = [
        payee(
            "p1",
            "Fernhill Market",
            14,
            Some("2026-11-16"),
            Some("Groceries"),
        ),
        payee("p2", "Harbor Hardware", 1, Some("2026-11-10"), None),
        payee("p3", "Quiet Corner Books", 0, None, None),
    ];
    assert_eq!(matching(&payees, " HAR ").len(), 1);
    assert_eq!(matching(&payees, "").len(), 3);
    assert_eq!(
        usage(&payees[0]),
        "14 transactions, last Nov 16. Always Groceries"
    );
    assert_eq!(usage(&payees[1]), "1 transaction, Nov 10");
    assert_eq!(usage(&payees[2]), "Not used yet");

    assert_eq!(
        name_problem(&payees, None, "  "),
        Some("Give the payee a name")
    );
    assert_eq!(
        name_problem(&payees, None, "fernhill market"),
        Some("A payee has that name already")
    );
    assert_eq!(name_problem(&payees, Some("p1"), "Fernhill Market"), None);
    assert_eq!(name_problem(&payees, None, "Lantern Cafe"), None);
}

#[test]
fn a_payee_can_merge_into_any_other_listed_by_name() {
    let payees = [
        payee("p1", "fernhill market", 0, None, None),
        payee("p2", "Brightline Power", 0, None, None),
        payee("p3", "Fernhill Mkt", 0, None, None),
    ];
    let targets = crate::merge::merge_targets(&payees, "p3");
    let ids: Vec<&str> = targets.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, ["p2", "p1"]);
}
