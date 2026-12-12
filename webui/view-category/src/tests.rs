use fgbudget_webui_component_transactions::Period;
use fgbudget_webui_model::Month;

use crate::period::query;

fn november() -> Month {
    "2026-11".parse().unwrap()
}

#[test]
fn category_query_pins_the_category_and_leaves_open_filters_out() {
    let open = query("cat-rent", Period::All, november(), "", "");
    assert_eq!(open.category_id.as_deref(), Some("cat-rent"));
    assert_eq!(
        (open.payee_id, open.account_id, open.from, open.to),
        (None, None, None, None)
    );
    let narrowed = query("cat-rent", Period::Month, november(), "payee-1", "acct-1");
    assert_eq!(narrowed.payee_id.as_deref(), Some("payee-1"));
    assert_eq!(narrowed.account_id.as_deref(), Some("acct-1"));
    assert_eq!(
        narrowed.from.map(|date| date.to_string()).as_deref(),
        Some("2026-11-01")
    );
    assert!(!narrowed.uncategorized && narrowed.search.is_empty());
}

#[test]
fn category_ledger_shows_only_its_parts_of_a_split_including_refunds() {
    use crate::ledger::category_amount;
    use fgbudget_webui_model::Split;
    let part = |id: &str, amount| Split {
        category_id: Some(id.to_owned()),
        category_name: None,
        amount,
        notes: String::new(),
    };
    let parts = [part("food", -800), part("home", -300), part("food", 100)];
    assert_eq!(category_amount(&parts, -1000, "food"), -700);
    assert_eq!(category_amount(&[], -1000, "food"), -1000);
}
