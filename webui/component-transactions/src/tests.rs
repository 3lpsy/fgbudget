use fgbudget_webui_model::{Date, Month, Split, Transaction, TransactionSummary};
use fgbudget_webui_money::Key;

use crate::draft::{Draft, Flow, SplitDraft};
use crate::{Period, count_line, day_groups, total_line};

fn today() -> Date {
    "2026-11-16".parse().unwrap()
}

fn typed(amount: &[u8]) -> Draft {
    let mut draft = Draft::new(today(), Some("acct-credit".into()));
    for digit in amount {
        draft.pad.press(Key::Digit(*digit));
    }
    draft
}

fn transaction(id: &str, date: &str, amount: i64) -> Transaction {
    Transaction {
        categorized_at: None,
        id: id.into(),
        date: date.parse().unwrap(),
        account_id: "acct-credit".into(),
        account_name: "Credit card".into(),
        payee_id: None,
        payee_name: "Fernhill Market".into(),
        category_id: Some("cat-groceries".into()),
        category_name: Some("Groceries".into()),
        amount,
        notes: String::new(),
        cleared: true,
        reconciled: false,
        imported: false,
        pending: false,
        transfer_account_id: None,
        transfer_account_name: None,
        transfer_transaction_id: None,
        has_transfer_text: false,
        splits: Vec::new(),
        needs_category: false,
        merged: None,
        recurring_id: None,
        mail_id: None,
    }
}

#[test]
fn an_expense_is_negative_and_income_positive() {
    let mut draft = typed(&[4, 2]);
    draft.payee = " Fernhill Market ".into();
    draft.category_id = "cat-groceries".into();
    let input = draft.to_input(None).unwrap();
    assert_eq!(
        (input.amount, input.payee_name.as_str()),
        (-4_200, "Fernhill Market")
    );
    assert_eq!(input.category_id.as_deref(), Some("cat-groceries"));
    draft.flow = Flow::Income;
    assert_eq!(draft.to_input(None).unwrap().amount, 4_200);
}

#[test]
fn a_draft_says_what_is_missing() {
    assert_eq!(
        Draft::new(today(), None).to_input(None),
        Err("Enter an amount")
    );
    let mut draft = typed(&[5]);
    draft.account_id.clear();
    assert_eq!(draft.to_input(None), Err("Choose an account"));
    assert_eq!(
        draft.to_input(Some("acct-checking")).unwrap().account_id,
        "acct-checking"
    );
    draft.date = "2026-02-30".into();
    assert_eq!(draft.to_input(Some("acct-checking")), Err("Choose a date"));
}

#[test]
fn a_transfer_needs_another_account_and_carries_no_payee_or_category() {
    let mut draft = typed(&[5, 0]);
    draft.flow = Flow::Transfer;
    draft.payee = "ignored".into();
    draft.category_id = "cat-groceries".into();
    assert_eq!(draft.to_input(None), Err("Choose the account it goes to"));
    draft.to_account_id = "acct-credit".into();
    assert_eq!(draft.to_input(None), Err("Choose the account it goes to"));
    draft.to_account_id = "acct-savings".into();
    let input = draft.to_input(None).unwrap();
    assert_eq!(
        (input.amount, input.transfer_account_id.as_deref()),
        (-5_000, Some("acct-savings"))
    );
    assert!(input.payee_name.is_empty() && input.category_id.is_none());
}

#[test]
fn an_edited_transfer_sends_back_the_category_it_has() {
    let mut draft = typed(&[5, 0]);
    draft.id = Some("tx-mortgage".into());
    draft.flow = Flow::Transfer;
    draft.category_id = "cat-housing".into();
    draft.to_account_id = "acct-savings".into();
    let input = draft.to_input(None).unwrap();
    assert_eq!(input.category_id.as_deref(), Some("cat-housing"));
}

#[test]
fn a_split_must_cover_the_amount_exactly() {
    let mut draft = typed(&[9, 6]);
    draft.category_id = "cat-pets".into();
    draft.start_split();
    assert_eq!(
        draft.splits[0],
        SplitDraft {
            category_id: "cat-pets".into(),
            amount: "96.00".into()
        }
    );
    assert_eq!(draft.split_left(), Some(0));
    assert_eq!(draft.to_input(None), Err("The split does not add up"));

    draft.splits[0].amount = "40".into();
    draft.splits[1] = SplitDraft {
        category_id: "cat-household".into(),
        amount: "16.5".into(),
    };
    assert_eq!(draft.split_left(), Some(3_950));
    assert_eq!(draft.to_input(None), Err("The split does not add up"));

    draft.splits.push(SplitDraft {
        category_id: String::new(),
        amount: "39.50".into(),
    });
    assert_eq!(draft.split_left(), Some(0));
    let input = draft.to_input(None).unwrap();
    assert_eq!(
        input
            .splits
            .iter()
            .map(|split| split.amount)
            .collect::<Vec<_>>(),
        [-4_000, -1_650, -3_950]
    );
    assert_eq!(
        input.splits.iter().map(|split| split.amount).sum::<i64>(),
        input.amount
    );
    assert!(input.category_id.is_none() && input.splits[2].category_id.is_none());

    draft.splits[2].amount = "x".into();
    assert_eq!(draft.split_left(), None);
    draft.end_split();
    assert_eq!(draft.category_id, "cat-pets");
}

#[test]
fn an_edit_starts_from_the_transaction_and_sends_it_back_unchanged() {
    let mut original = transaction("tx-1", "2026-11-15", -9_600);
    original.category_id = None;
    original.splits = vec![
        Split {
            category_id: Some("cat-pets".into()),
            category_name: Some("Pets".into()),
            amount: -4_000,
            notes: String::new(),
        },
        Split {
            category_id: Some("cat-hobbies".into()),
            category_name: Some("Hobbies".into()),
            amount: -5_600,
            notes: String::new(),
        },
    ];
    let draft = Draft::from_transaction(&original);
    assert_eq!(
        (draft.flow, draft.pad.text().as_str()),
        (Flow::Expense, "96")
    );
    let input = draft.to_input(None).unwrap();
    assert_eq!(
        (input.amount, input.date, input.cleared),
        (-9_600, original.date, true)
    );
    assert_eq!(input.splits.len(), 2);
}

#[test]
fn a_zero_row_saves_an_edit_but_a_new_one_needs_an_amount() {
    let mut draft = Draft::from_transaction(&transaction("tx-zero", "2026-11-15", 0));
    draft.notes = "Card check".into();
    let input = draft.to_input(None).unwrap();
    assert_eq!((input.amount, input.notes.as_str()), (0, "Card check"));
    assert_eq!(typed(&[]).to_input(None), Err("Enter an amount"));
}

fn part(category: &str, amount: i64) -> Split {
    Split {
        category_id: Some(category.into()),
        category_name: None,
        amount,
        notes: String::new(),
    }
}

#[test]
fn a_split_keeps_a_part_of_the_other_sign_and_a_zero_part() {
    let mut paycheck = transaction("tx-pay", "2026-11-15", 255_000);
    paycheck.category_id = None;
    paycheck.splits = vec![part("cat-salary", 300_000), part("cat-taxes", -45_000)];
    let draft = Draft::from_transaction(&paycheck);
    assert_eq!(
        (
            draft.splits[0].amount.as_str(),
            draft.splits[1].amount.as_str()
        ),
        ("3000.00", "-450.00")
    );
    assert_eq!(draft.split_left(), Some(0));
    let input = draft.to_input(None).unwrap();
    let parts: Vec<i64> = input.splits.iter().map(|split| split.amount).collect();
    assert_eq!((input.amount, parts), (255_000, vec![300_000, -45_000]));

    let mut returned = transaction("tx-ret", "2026-11-15", -8_000);
    returned.category_id = None;
    returned.splits = vec![
        part("cat-groceries", -10_000),
        part("cat-household", 2_000),
        part("cat-pets", 0),
    ];
    let draft = Draft::from_transaction(&returned);
    assert_eq!(draft.splits[1].amount, "-20.00");
    let parts: Vec<i64> = draft
        .to_input(None)
        .unwrap()
        .splits
        .iter()
        .map(|split| split.amount)
        .collect();
    assert_eq!(parts, [-10_000, 2_000, 0]);
}

#[test]
fn a_save_keeps_what_changed_on_the_server_in_the_fields_left_alone() {
    let opened = transaction("tx-1", "2026-11-15", -4_200);
    let mut draft = Draft::from_transaction(&opened);
    draft.notes = "for the party".into();
    // Meanwhile the bank posts it with the tip and another member files it elsewhere.
    let mut live = opened.clone();
    live.amount = -5_000;
    live.date = "2026-11-16".parse().unwrap();
    live.cleared = false;
    live.category_id = Some("cat-dining".into());
    let input = draft.rebased(&opened, &live).to_input(None).unwrap();
    assert_eq!(
        (
            input.amount,
            input.date,
            input.cleared,
            input.notes.as_str()
        ),
        (-5_000, live.date, false, "for the party")
    );
    assert_eq!(input.category_id.as_deref(), Some("cat-dining"));

    // A field the person changed wins over the newer value.
    draft.category_id = "cat-gifts".into();
    draft.pad = fgbudget_webui_money::Keypad::from_minor(4_500);
    let input = draft.rebased(&opened, &live).to_input(None).unwrap();
    assert_eq!(input.category_id.as_deref(), Some("cat-gifts"));
    assert_eq!(input.amount, -4_500);

    // Flipping the kind takes the cleared category with it.
    let mut flipped = Draft::from_transaction(&opened);
    flipped.flow = Flow::Income;
    flipped.category_id.clear();
    let input = flipped.rebased(&opened, &live).to_input(None).unwrap();
    assert_eq!((input.amount, input.category_id), (4_200, None));
}

#[test]
fn days_group_in_order_with_their_sums() {
    let list = [
        transaction("a", "2026-11-16", -8_450),
        transaction("b", "2026-11-16", -1_800),
        transaction("c", "2026-11-15", 300_000),
    ];
    let groups = day_groups(&list);
    assert_eq!(groups.len(), 2);
    assert_eq!(
        (
            groups[0].0.to_string().as_str(),
            groups[0].1,
            groups[0].2.len()
        ),
        ("2026-11-16", -10_250, 2)
    );
    assert_eq!((groups[1].1, groups[1].2[0].id.as_str()), (300_000, "c"));
}

#[test]
fn the_side_a_transfer_arrives_on_is_still_money_in_after_an_edit() {
    let mut arrived = transaction("tx-in", "2026-11-10", 2_500);
    arrived.account_id = "acct-savings".into();
    arrived.transfer_account_id = Some("acct-credit".into());
    let mut draft = Draft::from_transaction(&arrived);
    draft.notes = "moved".into();
    let input = draft.to_input(None).unwrap();
    assert_eq!(
        (input.account_id.as_str(), input.amount),
        ("acct-savings", 2_500)
    );
    assert_eq!(input.transfer_account_id.as_deref(), Some("acct-credit"));

    // The side it left is money out, as a new transfer is.
    let mut left = transaction("tx-out", "2026-11-10", -2_500);
    left.transfer_account_id = Some("acct-savings".into());
    let input = Draft::from_transaction(&left).to_input(None).unwrap();
    assert_eq!(input.amount, -2_500);
}

#[test]
fn selecting_rows_toggles_each_and_shift_takes_the_run_between() {
    use crate::select::{ranged, toggled as picked_after};
    let ids = |list: &[&str]| -> Vec<String> { list.iter().map(|id| (*id).to_owned()).collect() };
    assert_eq!(picked_after(&[], "a"), ids(&["a"]));
    assert_eq!(picked_after(&ids(&["a"]), "b"), ids(&["a", "b"]));
    assert_eq!(picked_after(&ids(&["a", "b"]), "a"), ids(&["b"]));
    assert_eq!(picked_after(&ids(&["a", "b"]), "c"), ids(&["a", "b", "c"]));
    let order = ids(&["a", "b", "c", "d", "e"]);
    assert_eq!(
        ranged(&order, &ids(&["b"]), Some("b"), "d"),
        ids(&["b", "c", "d"])
    );
    assert_eq!(
        ranged(&order, &ids(&["e", "d"]), Some("d"), "b"),
        ids(&["e", "d", "b", "c"])
    );
    // With no row pressed before, Shift is a plain press.
    assert_eq!(ranged(&order, &ids(&["a"]), None, "c"), ids(&["a", "c"]));
}

#[test]
fn a_bulk_action_says_what_it_did_and_offers_a_rule_for_one_shared_payee() {
    use crate::select::{always_after, count_line, verb};
    use fgbudget_webui_component_kit::PickOption;
    use fgbudget_webui_model::{BulkAction, BulkDone, CommonPayee, Skipped, done_words};
    let filed = BulkAction::SetCategory {
        category_id: Some("dining".into()),
    };
    let skipped = |reason: &str| Skipped {
        id: "x".into(),
        reason: reason.into(),
    };
    let done = BulkDone {
        applied: 46,
        skipped: vec![
            skipped("transfer"),
            skipped("reconciled"),
            skipped("transfer"),
            skipped("reconciled"),
        ],
        previous: Vec::new(),
        common_payee: Some(CommonPayee {
            id: "p1".into(),
            name: "Lantern Cafe".into(),
        }),
    };
    assert_eq!(
        done_words(verb(&filed), done.applied, &done.skipped),
        "Categorized 46, skipped 4 (2 transfers, 2 reconciled)"
    );
    assert_eq!(done_words(verb(&BulkAction::Delete), 3, &[]), "Deleted 3");
    let names = [PickOption::new("dining", "Dining", "Everyday")];
    let always = always_after(&filed, &done, &names);
    assert_eq!(
        always.map(|(payee, id, name)| (payee.name, id, name)),
        Some(("Lantern Cafe".into(), "dining".into(), "Dining".into()))
    );
    assert_eq!(
        always_after(&BulkAction::SetCleared { cleared: true }, &done, &names),
        None
    );
    assert_eq!(
        (count_line(0, false), count_line(3, false)),
        ("Select rows".to_owned(), "3 selected".to_owned())
    );
    assert_eq!(count_line(3, true), "Everything that matches is selected");
}

#[test]
fn a_merge_candidate_says_when_and_where_and_names_a_transfers_other_side() {
    use crate::merge::where_line;
    let row = transaction("tx-1", "2026-11-13", -6_400);
    assert_eq!(where_line(&row, today(), false), "Fri Nov 13, Credit card");
    assert_eq!(
        where_line(&row, today(), true),
        "Fri Nov 13, Credit card, other side of the transfer"
    );
}

#[test]
fn a_candidate_says_how_far_off_it_is_only_when_it_is_not_exact() {
    use crate::merge::off_line;
    use fgbudget_webui_model::{MergeCandidate, MergeKind, MergeSource};
    let candidate = |amount_off, days_apart| MergeCandidate {
        transaction: transaction("tx-2", "2026-11-13", -6_400),
        source: MergeSource::Bank,
        score: 90,
        amount_off,
        days_apart,
        counterpart: false,
        link: MergeKind::Merge,
    };
    assert_eq!(off_line(&candidate(0, 0)), None);
    assert_eq!(
        off_line(&candidate(0, 1)).as_deref(),
        Some("Same amount, 1 day apart")
    );
    assert_eq!(
        off_line(&candidate(250, 0)).as_deref(),
        Some("2.50 off, same day")
    );
    assert_eq!(
        off_line(&candidate(1_050, 3)).as_deref(),
        Some("10.50 off, 3 days apart")
    );
}

#[test]
fn split_apart_says_what_comes_back_and_in_which_order() {
    use crate::merge::{back_line, split_line};
    use fgbudget_webui_model::{MergeKind, Merged, SplitApart};
    let one = split_line(Merged {
        count: 1,
        can_split: true,
        kind: MergeKind::Merge,
    });
    assert!(one.starts_with("Split apart brings back the transaction"));
    let three = split_line(Merged {
        count: 3,
        can_split: true,
        kind: MergeKind::Merge,
    });
    assert!(three.starts_with("3 transactions") && three.ends_with("the newest merge first."));
    let locked = split_line(Merged {
        count: 1,
        can_split: false,
        kind: MergeKind::Merge,
    });
    assert!(locked.contains("reconciled"));
    let apart = SplitApart {
        kept: None,
        restored: transaction("tx-2", "2026-11-13", -6_400),
    };
    assert_eq!(
        back_line(&apart),
        "Split apart: Fernhill Market \u{2212}64.00 is back"
    );
}

#[test]
fn a_linked_transfer_says_so_and_what_split_apart_makes_of_it() {
    use crate::merge::split_line;
    use fgbudget_webui_model::{MergeKind, Merged};
    let linked = Merged {
        count: 1,
        can_split: true,
        kind: MergeKind::Transfer,
    };
    assert_eq!(
        split_line(linked),
        "Split apart makes these two separate transactions again."
    );
    let locked = split_line(Merged {
        can_split: false,
        ..linked
    });
    assert!(locked.contains("reconciled"));
}

#[test]
fn two_selected_rows_are_linked_only_as_money_out_of_one_account_into_another() {
    use crate::select::is_transfer_pair;
    let out = transaction("tx-out", "2026-11-09", -25_000);
    let arrival = Transaction {
        account_id: "acct-checking".into(),
        ..transaction("tx-in", "2026-11-09", 25_000)
    };
    let same_account = transaction("tx-same", "2026-11-09", 25_000);
    let also_out = Transaction {
        account_id: "acct-checking".into(),
        ..transaction("tx-also-out", "2026-11-09", -25_000)
    };
    let transfer = Transaction {
        transfer_account_id: Some("acct-credit".into()),
        ..arrival.clone()
    };
    let picked = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| (*id).to_owned()).collect() };
    let shown = [out.clone(), arrival, same_account, also_out];
    assert!(is_transfer_pair(&picked(&["tx-out", "tx-in"]), &shown));
    assert!(is_transfer_pair(&picked(&["tx-in", "tx-out"]), &shown));
    assert!(!is_transfer_pair(&picked(&["tx-out", "tx-same"]), &shown));
    assert!(!is_transfer_pair(
        &picked(&["tx-out", "tx-also-out"]),
        &shown
    ));
    assert!(!is_transfer_pair(&picked(&["tx-out"]), &shown));
    assert!(!is_transfer_pair(
        &picked(&["tx-out", "tx-in", "tx-same"]),
        &shown
    ));
    // The two sides of a transfer that already stands are not linked again.
    assert!(!is_transfer_pair(
        &picked(&["tx-out", "tx-in"]),
        &[out, transfer]
    ));
}

fn november() -> Month {
    "2026-11".parse().unwrap()
}

#[test]
fn period_spans_the_month_or_the_twelve_that_end_with_it() {
    let text = |period: Period, month: Month| {
        let (from, to) = period.range(month);
        (
            from.map(|date| date.to_string()),
            to.map(|date| date.to_string()),
        )
    };
    let some = |from: &str, to: &str| (Some(from.to_owned()), Some(to.to_owned()));
    assert_eq!(
        text(Period::Month, november()),
        some("2026-11-01", "2026-11-30")
    );
    assert_eq!(
        text(Period::Year, november()),
        some("2025-12-01", "2026-11-30")
    );
    assert_eq!(text(Period::All, november()), (None, None));
    let february: Month = "2028-02".parse().unwrap();
    assert_eq!(
        text(Period::Month, february),
        some("2028-02-01", "2028-02-29")
    );
    let december: Month = "2026-12".parse().unwrap();
    assert_eq!(
        text(Period::Month, december),
        some("2026-12-01", "2026-12-31")
    );
    for period in Period::ALL {
        assert_eq!(Period::from_key(period.key()), period);
    }
    assert_eq!(Period::from_key("nonsense"), Period::Month);
}

#[test]
fn period_total_counts_and_sums() {
    let one = TransactionSummary {
        count: 1,
        amount: -1250,
    };
    assert_eq!(total_line(one), "1 transaction, \u{2212}12.50");
    let many = TransactionSummary {
        count: 12,
        amount: 300_000,
    };
    assert_eq!(total_line(many), "12 transactions, 3,000.00");
}

#[test]
fn period_the_count_says_how_much_of_the_list_is_shown() {
    assert_eq!(count_line(50, true), "The newest 50");
    assert_eq!(count_line(12, false), "12 transactions");
    assert_eq!(count_line(1, false), "1 transaction");
    assert_eq!(count_line(0, false), "0 transactions");
}
