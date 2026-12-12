use fgbudget_webui_model::{
    Action, ActionField, Condition, ConditionField, ConditionOp, Match, ProposalRow, Receipt,
    ReceiptLine, Rule,
};

use crate::always::{always_line, always_yes, filed_words};
use crate::{
    Clash, clash, clash_words, is_move, more_words, receipt_splits, row_label, side_words,
    skip_words, when_words, where_words,
};

fn receipt(lines: &[i64], extra: i64) -> Receipt {
    Receipt {
        merchant: "Parcelbay".into(),
        reference: Some("order 4471".into()),
        lines: lines
            .iter()
            .map(|amount| ReceiptLine {
                description: format!("Item {amount}"),
                amount: *amount,
                category_id: None,
                category_name: None,
            })
            .collect(),
        extra,
        total: lines.iter().sum::<i64>() + extra,
    }
}

#[test]
fn shipping_and_tax_are_shared_and_the_parts_sum_to_the_charge() {
    let categories = [
        Some("cat-pets".to_owned()),
        None,
        Some("cat-hobbies".to_owned()),
    ];
    let splits = receipt_splits(-9_600, &receipt(&[4_000, 1_600, 3_200], 800), &categories);
    assert_eq!(
        splits.iter().map(|split| split.amount).collect::<Vec<_>>(),
        [-4_364, -1_745, -3_491]
    );
    assert_eq!(splits.iter().map(|split| split.amount).sum::<i64>(), -9_600);
    assert_eq!(splits[0].category_id.as_deref(), Some("cat-pets"));
    assert_eq!(splits[1].category_id, None);
    assert_eq!(splits[2].notes, "Item 3200");
}

#[test]
fn a_charge_that_differs_from_the_receipt_still_splits_exactly() {
    // The card was charged a cent more than the receipt says.
    let splits = receipt_splits(-5_401, &receipt(&[2_400, 2_600], 400), &[]);
    assert_eq!(splits.iter().map(|split| split.amount).sum::<i64>(), -5_401);
    // A refund keeps its sign.
    let refund = receipt_splits(3_000, &receipt(&[1_000, 2_000], 0), &[]);
    assert_eq!(
        refund.iter().map(|split| split.amount).collect::<Vec<_>>(),
        [1_000, 2_000]
    );
}

#[test]
fn proposals_rows_read_in_plain_words_with_money_as_money() {
    assert_eq!(
        side_words(Some("Groceries"), None).as_deref(),
        Some("Groceries")
    );
    assert_eq!(side_words(None, Some(30_000)).as_deref(), Some("300.00"));
    assert_eq!(
        side_words(None, Some(-1_250)).as_deref(),
        Some("\u{2212}12.50")
    );
    assert_eq!(side_words(None, None), None);
    assert_eq!(when_words("2026-11-12"), "Nov 12");
    assert_eq!(when_words("2026-11"), "November 2026");
    assert_eq!(when_words("soon"), "soon");
    let row = ProposalRow {
        label: "Greenway Co-op".into(),
        date: Some("2026-11-12".into()),
        account: Some("Credit card".into()),
        ..ProposalRow::default()
    };
    assert_eq!(
        (row_label(&row), where_words(&row).as_str()),
        ("Greenway Co-op", "Nov 12, Credit card")
    );
    let gone = ProposalRow::default();
    assert_eq!(
        (row_label(&gone), where_words(&gone).as_str()),
        ("Missing", "")
    );
    assert_eq!(more_words(12), "and 12 more");
}

#[test]
fn proposals_every_skip_reason_has_words_and_an_unknown_one_still_reads() {
    let reasons = [
        "transfer",
        "split",
        "part",
        "reconciled",
        "closed_account",
        "not_found",
        "stale",
        "wrong_kind",
        "no_suggestion",
    ];
    for reason in reasons {
        assert_ne!(skip_words(reason), "Left as it is", "{reason}");
        assert!(!skip_words(reason).contains('_'));
    }
    assert_eq!(skip_words("something_new"), "Left as it is");
}

fn payee_rule(id: &str, payee: &str, category: &str, editable: bool) -> Rule {
    Rule {
        recurring_id: None,
        id: id.into(),
        r#match: Match::All,
        conditions: vec![Condition {
            value_to: None,
            field: ConditionField::Payee,
            op: ConditionOp::Is,
            value: payee.into(),
        }],
        actions: vec![
            Action {
                recurring: None,
                field: ActionField::Category,
                value: category.into(),
            },
            Action {
                recurring: None,
                field: ActionField::Cleared,
                value: "true".into(),
            },
        ],
        summary: String::new(),
        outcome: String::new(),
        editable,
        problems: Vec::new(),
    }
}

#[test]
fn always_finds_the_payees_rule_and_moves_it_rather_than_adding_another() {
    let mut narrower = payee_rule("rule-2", "payee-kiln", "cat-gifts", true);
    narrower.conditions.push(Condition {
        value_to: None,
        field: ConditionField::Amount,
        op: ConditionOp::Is,
        value: "-500".into(),
    });
    let rules = [
        narrower,
        payee_rule("rule-1", "payee-kiln", "cat-pets", true),
    ];
    assert_eq!(clash(&rules, None, "cat-food"), Clash::New);
    assert_eq!(clash(&rules, Some("payee-other"), "cat-food"), Clash::New);
    assert_eq!(clash(&rules, Some("payee-kiln"), "cat-pets"), Clash::Same);
    let other = clash(&rules, Some("payee-kiln"), "cat-food");
    let Clash::Other { rule, category_id } = &other else {
        panic!("a rule files it elsewhere: {other:?}");
    };
    assert_eq!(
        (rule.id.as_str(), category_id.as_str()),
        ("rule-1", "cat-pets")
    );
    assert!(is_move(&other));
    let locked = clash(
        &[payee_rule("rule-3", "payee-kiln", "cat-pets", false)],
        Some("payee-kiln"),
        "cat-food",
    );
    assert!(!is_move(&locked));
}

#[test]
fn a_rule_only_another_app_edits_never_proves_the_payee_filed() {
    // Its list may leave out a date condition, so it may file only some of the payee's rows.
    let locked = payee_rule("dated-rule", "payee-kiln", "cat-pets", false);
    let rules = std::slice::from_ref(&locked);
    assert_eq!(clash(rules, Some("payee-kiln"), "cat-pets"), Clash::New);
    // Filing elsewhere it may hold every row, so no rule is added beside it.
    let elsewhere = clash(rules, Some("payee-kiln"), "cat-food");
    assert!(matches!(&elsewhere, Clash::Other { rule, .. } if rule.id == "dated-rule"));
    assert!(!is_move(&elsewhere));
    // An editable rule elsewhere is moved even when the locked one names the new category.
    let moved = payee_rule("rule-1", "payee-kiln", "cat-food", true);
    let both = clash(&[locked, moved], Some("payee-kiln"), "cat-pets");
    assert!(matches!(&both, Clash::Other { rule, .. } if rule.id == "rule-1"));
    assert!(is_move(&both));
}

#[test]
fn always_says_what_the_rules_already_say_before_it_acts() {
    let named = |id: &str| {
        if id == "cat-pets" {
            "Pets".to_owned()
        } else {
            String::new()
        }
    };
    let moved = Clash::Other {
        rule: payee_rule("rule-1", "payee-kiln", "cat-pets", true),
        category_id: "cat-pets".into(),
    };
    let line = |more, clash: &Clash| always_line("Kiln and Clay", "Food", more, clash, named);
    assert_eq!(
        line(0, &Clash::New),
        "Always file Kiln and Clay under Food?"
    );
    assert_eq!(
        line(2, &Clash::New),
        "Always file Kiln and Clay under Food, and 2 more now?"
    );
    assert_eq!(
        line(1, &Clash::Same),
        "A rule already files Kiln and Clay under Food. File this and 1 more now?"
    );
    assert_eq!(
        line(0, &moved),
        "A rule files Kiln and Clay under Pets. Update it to Food and file this one now?"
    );
    assert_eq!(always_yes(&moved), "Update rule");
    let locked = Clash::Other {
        rule: payee_rule("rule-1", "payee-kiln", "cat-gone", false),
        category_id: "cat-gone".into(),
    };
    assert!(
        line(0, &locked)
            .starts_with("A rule from another app files Kiln and Clay under another category")
    );
    assert_eq!(always_yes(&locked), "File");
    assert_eq!(always_yes(&Clash::New), "Always file");
    let sheet = |rows: &[(&str, &Clash)]| {
        let rows: Vec<_> = rows
            .iter()
            .map(|(p, c)| ((*p).to_owned(), (*c).clone()))
            .collect();
        clash_words(&rows)
    };
    assert_eq!(sheet(&[("Kiln and Clay", &Clash::New)]), None);
    assert_eq!(
        sheet(&[
            ("Kiln and Clay", &moved),
            ("Kiln and Clay", &moved),
            ("Quarry", &Clash::Same)
        ])
        .as_deref(),
        Some(
            "Kiln and Clay already has a rule for another category: Accept always updates it. A rule already decides Quarry, so Accept always makes no other."
        )
    );
    assert_eq!(
        sheet(&[
            ("Kiln and Clay", &moved),
            ("Quarry", &moved),
            ("Tor", &locked),
            ("Fen", &Clash::Same)
        ])
        .as_deref(),
        Some(
            "2 payees already have a rule for another category: Accept always updates those rules. Rules already decide 2 of these payees, so Accept always makes no others for them."
        )
    );
}

fn block<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match future.as_mut().poll(&mut context) {
        std::task::Poll::Ready(value) => value,
        std::task::Poll::Pending => panic!("the fixture answers at once"),
    }
}

#[test]
fn undo_takes_back_the_rules_the_one_always_call_reports_and_a_skip_changes_none() {
    use fgbudget_webui_model::{InboxApi, InboxBulkAction, InboxBulkInput, RuleApi};
    use fgbudget_webui_model_fixture::FixtureBackend;
    let always = |id: &str| InboxBulkInput {
        ids: vec![id.into()],
        action: InboxBulkAction::Categorize {
            category_id: "cat-hobbies".into(),
            always: true,
        },
    };
    // Quill has a rule for another category; Tidewater has none.
    for payee in ["Quill Stationers", "Tidewater Pharmacy"] {
        let backend = FixtureBackend::default();
        let before = block(backend.rules()).unwrap();
        let items = block(backend.inbox()).unwrap().items;
        let item = items
            .iter()
            .find(|item| item.transaction.payee_name == payee);
        let id = item.unwrap().id.clone();
        let done = block(backend.bulk_inbox(always(&id))).unwrap();
        let counted = (done.rules.moved.len(), done.rules.made.len());
        assert_eq!(
            counted,
            if payee.starts_with("Quill") {
                (1, 0)
            } else {
                (0, 1)
            }
        );
        assert_ne!(block(backend.rules()).unwrap(), before);
        block(crate::filing::undo_rules(&backend, &done.rules)).unwrap();
        assert_eq!(block(backend.rules()).unwrap(), before, "{payee}");
        // Answered already, the item is skipped and the rules stay as they are.
        let again = block(backend.bulk_inbox(always(&id))).unwrap();
        assert_eq!((again.applied, again.rules), (0, Default::default()));
        assert_eq!(block(backend.rules()).unwrap(), before);
    }
}

#[test]
fn an_always_answer_says_why_items_were_skipped_and_lasts_only_when_one_filed() {
    use fgbudget_webui_model::Skipped;
    let gone = |id: &str| Skipped {
        id: id.into(),
        reason: "not_found".into(),
    };
    assert_eq!(
        filed_words("Food", 0, &[gone("inbox-1")], true),
        "Filed 0 under Food, skipped 1 (1 no longer there)"
    );
    assert_eq!(
        filed_words("Food", 2, &[gone("inbox-1")], true),
        "Filed 2 under Food, skipped 1 (1 no longer there), now and from now on"
    );
    assert_eq!(filed_words("Food", 1, &[], false), "Filed 1 under Food");
}

#[test]
fn a_proposal_undo_stops_at_a_refusal_and_keeps_what_is_left_in_order() {
    use fgbudget_webui_model::{ProposalUndo, RuleApi};
    use fgbudget_webui_model_fixture::FixtureBackend;
    let backend = FixtureBackend::default();
    let rules = block(backend.rules()).unwrap();
    let mut plain = rules.iter().filter(|rule| rule.recurring_id.is_none());
    let (first, last) = (
        plain.next().unwrap().id.clone(),
        plain.next().unwrap().id.clone(),
    );
    let missing = ProposalUndo::DeleteTransaction {
        transaction_id: "tx-gone".into(),
    };
    let undo = vec![
        ProposalUndo::DeleteRule { rule_id: first },
        missing.clone(),
        ProposalUndo::DeleteRule {
            rule_id: last.clone(),
        },
    ];
    let (left, error) = block(crate::proposal_undo::take_back_all(&backend, undo))
        .unwrap()
        .unwrap();
    // The newest went, the refused one and the older wait to be tried again.
    assert!(error.is_not_found());
    assert_eq!(left.len(), 2);
    assert_eq!(left[1], missing);
    let kept = block(backend.rules()).unwrap();
    assert!(kept.iter().all(|rule| rule.id != last));
    assert_eq!(kept.len(), rules.len() - 1);
}
