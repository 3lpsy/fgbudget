use fgbudget_webui_model::{Confidence, Date, Suggested, SuggestionItem, Suggestions, Transaction};
use fgbudget_webui_money::Key;

use super::rows::{by_category, preticked, review_rows};
use super::words::{Asked, Line, Request, fill_for, line_for, request_for};
use crate::draft::{Draft, Flow};

fn suggested(category: Option<(&str, &str)>, confidence: Confidence, reason: &str) -> Suggested {
    Suggested {
        category_id: category.map(|(id, _)| id.to_owned()),
        category_name: category.map(|(_, name)| name.to_owned()),
        confidence,
        reason: reason.to_owned(),
        payee_id: None,
        payee_name: None,
        notes: None,
    }
}

fn dining() -> Suggested {
    suggested(
        Some(("cat-dining", "Dining out")),
        Confidence::High,
        "Most Lantern Cafe purchases are filed under Dining out",
    )
}

fn day() -> Date {
    "2026-11-16".parse().unwrap()
}

fn known() -> Vec<String> {
    vec![String::new(), "cat-dining".into(), "cat-groceries".into()]
}

fn saved(payee: &str, amount: i64) -> Transaction {
    Transaction {
        categorized_at: None,
        id: "tx-1".into(),
        date: day(),
        account_id: "acct-credit".into(),
        account_name: "Credit card".into(),
        payee_id: None,
        payee_name: payee.into(),
        category_id: None,
        category_name: None,
        amount,
        notes: String::new(),
        cleared: false,
        reconciled: false,
        imported: false,
        pending: false,
        transfer_account_id: None,
        transfer_account_name: None,
        transfer_transaction_id: None,
        has_transfer_text: false,
        splits: Vec::new(),
        needs_category: true,
        merged: None,
        recurring_id: None,
        mail_id: None,
    }
}

#[test]
fn suggest_line_says_the_category_the_reason_and_how_sure() {
    assert_eq!(line_for(&Asked::Idle, "", &known()), None);
    assert_eq!(line_for(&Asked::Waiting, "", &known()), Some(Line::Waiting));
    // The answer filled the empty field: the line says so and offers nothing.
    let answered = Asked::Answered(dining());
    assert_eq!(
        line_for(&answered, "cat-dining", &known()),
        Some(Line::Category {
            text: "Suggested: Dining out. Most Lantern Cafe purchases are filed under Dining out"
                .into(),
            is_sure: true,
            can_use: false,
        })
    );
    // The person had chosen another one: it stays, and the suggestion is offered.
    let offered = line_for(&answered, "cat-groceries", &known());
    assert!(matches!(
        offered,
        Some(Line::Category { can_use: true, .. })
    ));
    let unsure = suggested(Some(("cat-dining", "Dining out")), Confidence::Low, " ");
    assert_eq!(
        line_for(&Asked::Answered(unsure), "", &known()),
        Some(Line::Category {
            text: "Suggested: Dining out.".into(),
            is_sure: false,
            can_use: true,
        })
    );
}

#[test]
fn suggest_line_says_the_reason_without_a_category_and_the_servers_sentence_on_a_failure() {
    let none = suggested(
        None,
        Confidence::Low,
        "The model found no category that fits",
    );
    assert_eq!(
        line_for(&Asked::Answered(none), "cat-groceries", &known()),
        Some(Line::Nothing(
            "The model found no category that fits".into()
        ))
    );
    let failed = Asked::Failed("The model did not answer in time".into());
    assert_eq!(
        line_for(&failed, "", &known()),
        Some(Line::Failed("The model did not answer in time".into()))
    );
    // A category the field does not offer, such as income for money out, is not to be used.
    let other = suggested(Some(("cat-pay", "Paycheck")), Confidence::High, "Pay");
    assert!(matches!(
        line_for(&Asked::Answered(other), "", &known()),
        Some(Line::Category { can_use: false, .. })
    ));
}

#[test]
fn suggest_fills_only_an_empty_field_with_a_category_it_offers() {
    assert_eq!(
        fill_for(&dining(), "", &known()).as_deref(),
        Some("cat-dining")
    );
    assert_eq!(fill_for(&dining(), "cat-groceries", &known()), None);
    assert_eq!(fill_for(&dining(), "", &["cat-groceries".into()]), None);
    let none = suggested(None, Confidence::Low, "None fits");
    assert_eq!(fill_for(&none, "", &known()), None);
}

#[test]
fn suggest_asks_about_the_saved_transaction_until_its_payee_or_amount_changed() {
    let stored = saved("Lantern Cafe", -1_250);
    let mut form = Draft::from_transaction(&stored);
    form.notes = "with a friend".into();
    form.category_id = "cat-groceries".into();
    assert_eq!(
        request_for(&form, Some(&stored), "acct-checking"),
        Ok(Request::Saved("tx-1".into()))
    );
    // The other kind is another question: an answer to the first one is dropped.
    let mut flipped = form.clone();
    flipped.flow = Flow::Income;
    assert_ne!(
        request_for(&flipped, Some(&stored), "acct-checking"),
        Ok(Request::Saved("tx-1".into()))
    );
    form.payee = " Lantern Bakery ".into();
    let Ok(Request::Draft(draft)) = request_for(&form, Some(&stored), "acct-checking") else {
        panic!("a changed payee asks about the form");
    };
    assert_eq!(
        (
            draft.payee_name.as_str(),
            draft.amount,
            draft.account_id.as_str(),
            draft.notes.as_str()
        ),
        ("Lantern Bakery", -1_250, "acct-credit", "with a friend")
    );

    let mut new = Draft::new(day(), None);
    assert_eq!(
        request_for(&new, None, "acct-checking"),
        Err("Enter a payee first: the suggestion goes by it")
    );
    new.payee = "Lantern Cafe".into();
    assert_eq!(
        request_for(&new, None, "acct-checking"),
        Err("Enter an amount first")
    );
    new.pad.press(Key::Digit(7));
    let Ok(Request::Draft(draft)) = request_for(&new, None, "acct-checking") else {
        panic!("a typed form asks about itself");
    };
    assert_eq!(
        (draft.amount, draft.account_id.as_str()),
        (-700, "acct-checking")
    );
    assert_eq!(request_for(&new, None, ""), Err("Choose an account first"));
}

fn item(id: &str, suggestion: Option<Suggested>, error: Option<&str>) -> SuggestionItem {
    SuggestionItem {
        id: id.into(),
        suggestion,
        error: error.map(str::to_owned),
    }
}

#[test]
fn suggest_review_ticks_what_got_a_category_and_groups_the_ticked_by_category() {
    let shown = [
        Transaction {
            id: "tx-2".into(),
            ..saved("Fernhill Market", -8_450)
        },
        saved("Lantern Cafe", -1_250),
        Transaction {
            id: "tx-3".into(),
            ..saved("", -900)
        },
    ];
    let groceries = suggested(
        Some(("cat-groceries", "Groceries")),
        Confidence::Low,
        "Food",
    );
    let found = Suggestions {
        items: vec![
            item("tx-1", Some(dining()), None),
            item("tx-2", Some(groceries), None),
            item("tx-3", None, Some("not_applicable")),
            item(
                "tx-4",
                Some(suggested(None, Confidence::Low, "None fits")),
                None,
            ),
            item("tx-5", Some(dining()), None),
            item("tx-6", None, Some("model-unavailable")),
        ],
    };
    let rows = review_rows(&shown, &found);
    let said: Vec<(&str, i64, Option<&str>, bool, &str)> = rows
        .iter()
        .map(|row| {
            (
                row.payee.as_str(),
                row.amount,
                row.category.as_ref().map(|(_, name)| name.as_str()),
                row.is_sure,
                row.reason.as_str(),
            )
        })
        .collect();
    assert_eq!(
        said[..4],
        [
            (
                "Lantern Cafe",
                -1_250,
                Some("Dining out"),
                true,
                "Most Lantern Cafe purchases are filed under Dining out"
            ),
            ("Fernhill Market", -8_450, Some("Groceries"), false, "Food"),
            (
                "No payee",
                -900,
                None,
                false,
                "A transfer, a split or a row without a payee has none to suggest"
            ),
            ("No payee", 0, None, false, "None fits"),
        ]
    );
    assert_eq!(said[5].4, "The model did not answer");

    let ticked = preticked(&rows);
    assert_eq!(ticked, ["tx-1", "tx-2", "tx-5"]);
    assert_eq!(
        by_category(&rows, &ticked),
        [
            (
                "cat-dining".to_owned(),
                vec!["tx-1".to_owned(), "tx-5".to_owned()]
            ),
            ("cat-groceries".to_owned(), vec!["tx-2".to_owned()]),
        ]
    );
    // Unticked rows are left out, and a row without a category is never sent.
    let fewer = ["tx-5".to_owned(), "tx-3".to_owned()];
    assert_eq!(
        by_category(&rows, &fewer),
        [("cat-dining".to_owned(), vec!["tx-5".to_owned()])]
    );
}
