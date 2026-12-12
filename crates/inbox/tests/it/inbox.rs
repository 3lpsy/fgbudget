//! The inbox against a fake model endpoint and a fake bank bridge on loopback, on a budget in
//! a temporary data directory. Every payee and amount is invented.

use std::sync::Arc;

use fgbudget_bank_sync::{BankSync, LinkInput, SealKey, Settings as SyncSettings};
use fgbudget_bridge_fixtures::{
    ACCOUNT, FILE, FOOD, FakeBank, FakeModel, Home, PETS, at, bank_account, bank_transaction,
};
use fgbudget_categorizer::{Categorizer, Endpoint, Settings as ModelSettings};
use fgbudget_changes::{
    Imported, TransactionEdit, create_category, create_category_group, set_category_hidden,
    set_imported,
};
use fgbudget_file_store::FileId;
use fgbudget_inbox::{
    DuplicatePair, Inbox, InboxError, InboxSettings, ItemKind, ReceiptFacts, ReceiptLineFacts,
    Resolution,
};
use fgbudget_orm::inbox_item::Kind;
use fgbudget_queries::{find_inbox_finding, set_inbox_payload};
use fgbudget_simplefin::Limits;
use fgbudget_writes::millis_of;
use serde_json::json;

fn inbox(home: &Home, model: Option<&FakeModel>) -> Inbox {
    let categorizer = model.map(|model| {
        let endpoint = Endpoint::parse(&model.url()).unwrap();
        Categorizer::new(
            reqwest::Client::new(),
            ModelSettings::new(endpoint, "invented-model"),
        )
        .unwrap()
    });
    Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        categorizer,
        InboxSettings::default(),
    )
    .unwrap()
}

fn says(model: &FakeModel, category: &str, confidence: u8) {
    let reply = json!({"category": category, "confidence": confidence, "reason": "Looks like it"});
    model.reply("category_choice", reply);
}

/// One uncategorized transaction and the open item maintenance makes for it.
async fn asked(home: &Home, inbox: &Inbox, payee: &str) -> (String, String) {
    let transaction = home.enter("2026-03-05", -1234, Some(payee), None).await;
    inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let item = view
        .items
        .iter()
        .find(|item| item.transaction.id == transaction)
        .unwrap();
    (transaction, item.id.clone())
}

#[tokio::test]
async fn an_uncategorized_transaction_gets_one_item_with_the_models_suggestion() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 92);
    let inbox = inbox(&home, Some(&model));
    let transaction = home
        .enter("2026-03-05", -1234, Some("Pelican Grocery"), None)
        .await;

    let first = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((first.opened, first.applied), (1, 0));
    let again = inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!((again.opened, again.applied, again.closed), (0, 0, 0));
    assert_eq!(model.calls("category_choice"), 1);

    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!((view.counts.total, view.counts.categorize), (1, 1));
    assert_eq!(view.items[0].transaction.id, transaction);
    let ItemKind::Categorize {
        suggestion: Some(suggestion),
    } = &view.items[0].kind
    else {
        panic!("{:?}", view.items[0].kind);
    };
    assert_eq!(suggestion.category_id, FOOD);
    assert_eq!(suggestion.category_name, "Groceries");
    assert!(suggestion.is_sure);
    // Nothing was decided for the person.
    assert_eq!(home.transaction(&transaction).await.unwrap().category, None);
}

#[tokio::test]
async fn a_category_outside_the_budget_is_never_suggested() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, "not-a-category", 99);
    let inbox = inbox(&home, Some(&model));
    asked(&home, &inbox, "Pelican Grocery").await;
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!(view.items.len(), 1);
    assert_eq!(
        view.items[0].kind,
        ItemKind::Categorize { suggestion: None }
    );
}

#[tokio::test]
async fn a_model_that_is_down_still_opens_the_item_and_is_asked_again_later() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    model.fail(Some(503));
    let inbox = inbox(&home, Some(&model));
    let (_, item) = asked(&home, &inbox, "Pelican Grocery").await;

    model.fail(None);
    says(&model, PETS, 85);
    let later = inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!(later.opened, 0);
    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.items[0].id, item);
    let ItemKind::Categorize {
        suggestion: Some(suggestion),
    } = &view.items[0].kind
    else {
        panic!("{:?}", view.items[0].kind);
    };
    assert_eq!(suggestion.category_id, PETS);
}

#[tokio::test]
async fn a_malformed_reply_is_asked_again_a_bounded_number_of_times() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 85);
    let inbox = inbox(&home, Some(&model));

    // Two bad replies fit the default two retries: the third is taken.
    model.garble("category_choice", 2);
    asked(&home, &inbox, "Pelican Grocery").await;
    assert_eq!(model.calls("category_choice"), 3);
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let ItemKind::Categorize {
        suggestion: Some(suggestion),
    } = &view.items[0].kind
    else {
        panic!("{:?}", view.items[0].kind);
    };
    assert_eq!(suggestion.category_id, FOOD);

    // A third bad reply ends it for this run: the item opens with no suggestion.
    model.garble("category_choice", 3);
    let (transaction, _) = asked(&home, &inbox, "Heron Hardware").await;
    assert_eq!(model.calls("category_choice"), 6);
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let of = |view: &fgbudget_inbox::InboxView| {
        let item = view
            .items
            .iter()
            .find(|item| item.transaction.id == transaction);
        item.unwrap().kind.clone()
    };
    assert_eq!(of(&view), ItemKind::Categorize { suggestion: None });
    assert_eq!(home.transaction(&transaction).await.unwrap().category, None);

    // The next run asks about it once more, and then it is settled.
    inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!(model.calls("category_choice"), 7);
    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    assert!(matches!(
        of(&view),
        ItemKind::Categorize {
            suggestion: Some(_)
        }
    ));
    inbox.maintain(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(model.calls("category_choice"), 7);
}

#[tokio::test]
async fn truncated_replies_stop_the_run_after_three_and_are_asked_again_next_run() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 85);
    model.truncate("category_choice", usize::MAX);
    let inbox = inbox(&home, Some(&model));
    let payees = ["Pelican", "Heron", "Osprey", "Egret", "Ibis"];
    for (day, payee) in (1_i64..).zip(payees) {
        let date = format!("2026-03-0{day}");
        home.enter(&date, -1000 - day, Some(payee), None).await;
    }

    // Three transactions out of tokens, three requests each, and the last two are not asked.
    let cut = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((cut.truncated, cut.skipped, cut.opened), (3, 2, 5));
    assert_eq!((cut.answered, cut.unusable, cut.unanswered), (0, 0, 0));
    assert_eq!(model.calls("category_choice"), 9);
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let is_bare = |kind: &ItemKind| *kind == ItemKind::Categorize { suggestion: None };
    assert!(view.items.iter().all(|item| is_bare(&item.kind)));

    // The model answers again: all five open items get their suggestion, and none is new.
    model.truncate("category_choice", 0);
    let back = inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!((back.answered, back.truncated, back.skipped), (5, 0, 0));
    assert_eq!(back.opened, 0);
    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!(view.items.len(), 5);
    assert!(view.items.iter().all(|item| !is_bare(&item.kind)));
    inbox.maintain(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(model.calls("category_choice"), 14);
}

#[tokio::test]
async fn unsettled_item_stored_without_a_suggestion_is_asked_again() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, "no-such-category", 85);
    let inbox = inbox(&home, Some(&model));
    let (transaction, _) = asked(&home, &inbox, "Pelican Grocery").await;
    assert_eq!(model.calls("category_choice"), 1);

    // An open item that says nothing of being settled, as one stored after a failed run.
    let stored = find_inbox_finding(&home.db, FILE, Kind::Categorize, &transaction, "")
        .await
        .unwrap()
        .unwrap();
    let bare = r#"{"suggestion":null,"is_asked":true}"#.to_owned();
    set_inbox_payload(&home.db, stored, bare).await.unwrap();

    says(&model, PETS, 85);
    let again = inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!((again.answered, again.opened), (1, 0));
    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    let ItemKind::Categorize {
        suggestion: Some(suggestion),
    } = &view.items[0].kind
    else {
        panic!("{:?}", view.items[0].kind);
    };
    assert_eq!(suggestion.category_id, PETS);
}

#[tokio::test]
async fn history_suggests_a_category_without_any_model() {
    let home = Home::new().await;
    for day in ["2026-03-01", "2026-03-02", "2026-03-03"] {
        home.enter(day, -450, Some("Lantern Coffee"), Some(FOOD))
            .await;
    }
    let inbox = inbox(&home, None);
    asked(&home, &inbox, "Lantern Coffee").await;
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let ItemKind::Categorize {
        suggestion: Some(suggestion),
    } = &view.items[0].kind
    else {
        panic!("{:?}", view.items[0].kind);
    };
    assert_eq!(suggestion.category_id, FOOD);
}

#[tokio::test]
async fn categorize_sets_the_category_once_and_makes_no_rule() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (transaction, item) = asked(&home, &inbox, "Pelican Grocery").await;
    // As in a legacy upload after an account edit, only the account has a sync history.
    {
        use fgbudget_actual_orm::message_crdt::{Column, Entity};
        use sea_orm::{ColumnTrait, EntityTrait, QueryFilter};
        let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease
            .budget(&home.file, millis_of(at("2026-03-10")))
            .await
            .unwrap();
        Entity::delete_many()
            .filter(Column::Dataset.eq("transactions"))
            .filter(Column::Row.eq(&transaction))
            .filter(Column::Column.ne("acct"))
            .exec(budget.db())
            .await
            .unwrap();
    }
    let rules = home.rule_count().await;

    let answer = Resolution::Categorize {
        category_id: PETS.to_owned(),
        always: false,
    };
    inbox
        .resolve(FILE, &item, answer.clone(), at("2026-03-10"))
        .await
        .unwrap();
    assert_eq!(
        home.transaction(&transaction)
            .await
            .unwrap()
            .category
            .as_deref(),
        Some(PETS)
    );
    {
        let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease
            .budget(&home.file, millis_of(at("2026-03-10")))
            .await
            .unwrap();
        let row = fgbudget_actual_queries::transaction(budget.db(), &transaction)
            .await
            .unwrap()
            .unwrap();
        let expected = at("2026-03-10").to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        assert_eq!(row.categorized_at.as_deref(), Some(expected.as_str()));
    }
    assert_eq!(home.rule_count().await, rules);
    assert_eq!(inbox.counts(FILE).await.unwrap().total, 0);

    let twice = inbox.resolve(FILE, &item, answer, at("2026-03-10")).await;
    assert!(matches!(twice, Err(InboxError::NotFound(_))), "{twice:?}");
}

#[tokio::test]
async fn an_answer_for_another_kind_of_item_is_a_mismatch_and_leaves_it_open() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (transaction, item) = asked(&home, &inbox, "Pelican Grocery").await;
    for answer in [Resolution::Merge, Resolution::RejectReceipt] {
        let refused = inbox.resolve(FILE, &item, answer, at("2026-03-10")).await;
        assert!(matches!(refused, Err(InboxError::Mismatch)), "{refused:?}");
    }
    let unknown = Resolution::Categorize {
        category_id: "not-a-category".to_owned(),
        always: false,
    };
    assert!(
        inbox
            .resolve(FILE, &item, unknown, at("2026-03-10"))
            .await
            .is_err()
    );
    assert_eq!(inbox.counts(FILE).await.unwrap().categorize, 1);
    assert_eq!(home.transaction(&transaction).await.unwrap().category, None);
}

#[tokio::test]
async fn always_makes_a_rule_that_categorizes_the_next_import() {
    let (home, bank) = (Home::new().await, FakeBank::start().await);
    let key = SealKey::from_hex(&"5a".repeat(32)).unwrap();
    let sync = BankSync::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        reqwest::Client::new(),
        Limits::default(),
        key,
        SyncSettings::default(),
    )
    .unwrap();
    let connection = sync
        .connect(FILE, &bank.token(), at("2026-03-02"))
        .await
        .unwrap();
    let link = LinkInput {
        external_id: "ACT-1".to_owned(),
        external_name: "Everyday Checking".to_owned(),
        account_id: ACCOUNT.to_owned(),
        sync_start: Some("2026-03-01".parse().unwrap()),
    };
    sync.link_account(FILE, &connection.id, link, at("2026-03-02"))
        .await
        .unwrap();
    let first = bank_transaction("T-1", "2026-03-05", "-31.00", "Harbor Vet");
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "10.00",
        vec![first.clone()],
    )]);
    sync.sync_connection(&connection.id, at("2026-03-06"))
        .await
        .unwrap();

    let inbox = inbox(&home, None);
    inbox.maintain(FILE, at("2026-03-06")).await.unwrap();
    let view = inbox.inbox(FILE, at("2026-03-06")).await.unwrap();
    assert_eq!(view.items.len(), 1);
    let rules = home.rule_count().await;
    let answer = Resolution::Categorize {
        category_id: PETS.to_owned(),
        always: true,
    };
    inbox
        .resolve(FILE, &view.items[0].id, answer, at("2026-03-06"))
        .await
        .unwrap();
    assert_eq!(home.rule_count().await, rules + 1);

    let second = bank_transaction("T-2", "2026-03-08", "-18.50", "Harbor Vet");
    bank.set_accounts(vec![bank_account(
        "ACT-1",
        "Everyday Checking",
        "10.00",
        vec![first, second],
    )]);
    let summary = sync
        .sync_connection(&connection.id, at("2026-03-09"))
        .await
        .unwrap();
    assert_eq!(summary.added.len(), 1, "{summary:?}");
    let imported = home.transaction(&summary.added[0]).await.unwrap();
    assert_eq!(imported.category.as_deref(), Some(PETS));
    let after = inbox.maintain(FILE, at("2026-03-09")).await.unwrap();
    assert_eq!(after.opened, 0);
    assert_eq!(inbox.counts(FILE).await.unwrap().total, 0);
}

#[tokio::test]
async fn accept_applies_only_the_sure_suggestions() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    let inbox = inbox(&home, Some(&model));
    says(&model, FOOD, 60);
    let (unsure, unsure_item) = asked(&home, &inbox, "Pelican Grocery").await;
    says(&model, PETS, 92);
    let (sure, sure_item) = asked(&home, &inbox, "Harbor Vet").await;

    let ids = [unsure_item, sure_item, "no-such-item".to_owned()];
    assert_eq!(inbox.accept(FILE, &ids, at("2026-03-10")).await.unwrap(), 1);
    assert_eq!(
        home.transaction(&sure).await.unwrap().category.as_deref(),
        Some(PETS)
    );
    assert_eq!(home.transaction(&unsure).await.unwrap().category, None);
    assert_eq!(inbox.counts(FILE).await.unwrap().categorize, 1);
}

#[tokio::test]
async fn auto_apply_categorizes_only_when_switched_on_and_very_sure() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 95);
    let endpoint = Endpoint::parse(&model.url()).unwrap();
    let categorizer = Categorizer::new(
        reqwest::Client::new(),
        ModelSettings::new(endpoint, "invented-model"),
    )
    .unwrap();
    let settings = InboxSettings {
        auto_apply: true,
        ..InboxSettings::default()
    };
    let inbox = Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        Some(categorizer),
        settings,
    )
    .unwrap();
    let transaction = home
        .enter("2026-03-05", -1234, Some("Pelican Grocery"), None)
        .await;

    let done = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((done.opened, done.applied), (0, 1));
    assert_eq!(
        home.transaction(&transaction)
            .await
            .unwrap()
            .category
            .as_deref(),
        Some(FOOD)
    );
    assert_eq!(inbox.counts(FILE).await.unwrap().total, 0);
}

/// A bank transaction and a hand-entered one that may be the same purchase, as an open item.
async fn duplicate(home: &Home, inbox: &Inbox) -> (String, String, String) {
    let entered = home
        .enter("2026-03-04", -4000, Some("Harbor Vet"), Some(PETS))
        .await;
    let bank = home
        .enter("2026-03-05", -4500, Some("Harbor Vet"), None)
        .await;
    let pair = DuplicatePair {
        bank_transaction: bank.clone(),
        entered_transaction: entered.clone(),
        is_transfer: false,
    };
    let pairs = [pair];
    assert_eq!(
        inbox
            .open_duplicates(FILE, &pairs, at("2026-03-10"))
            .await
            .unwrap(),
        1
    );
    assert_eq!(
        inbox
            .open_duplicates(FILE, &pairs, at("2026-03-11"))
            .await
            .unwrap(),
        0
    );
    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    let item = view
        .items
        .iter()
        .find(|item| matches!(&item.kind, ItemKind::Duplicate { other, .. } if other.id == entered))
        .unwrap();
    assert_eq!(item.transaction.id, bank);
    (bank, entered, item.id.clone())
}

#[tokio::test]
async fn merge_keeps_the_banks_transaction_with_the_entered_ones_category() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (bank, entered, item) = duplicate(&home, &inbox).await;

    inbox
        .resolve(FILE, &item, Resolution::Merge, at("2026-03-11"))
        .await
        .unwrap();
    let kept = home.transaction(&bank).await.unwrap();
    assert_eq!((kept.amount, kept.category.as_deref()), (-4500, Some(PETS)));
    assert!(home.transaction(&entered).await.is_none());
    assert_eq!(inbox.counts(FILE).await.unwrap().duplicates, 0);
}

#[tokio::test]
async fn keep_both_changes_no_transaction_and_closes_the_item() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (bank, entered, item) = duplicate(&home, &inbox).await;
    let before = home.transactions().await;

    inbox
        .resolve(FILE, &item, Resolution::KeepBoth, at("2026-03-11"))
        .await
        .unwrap();
    assert_eq!(home.transactions().await, before);
    assert!(home.transaction(&bank).await.is_some() && home.transaction(&entered).await.is_some());
    assert_eq!(inbox.counts(FILE).await.unwrap().total, 0);
    // The same pair is not asked about again.
    let pair = DuplicatePair {
        bank_transaction: bank,
        entered_transaction: entered,
        is_transfer: false,
    };
    assert_eq!(
        inbox
            .open_duplicates(FILE, &[pair], at("2026-03-12"))
            .await
            .unwrap(),
        0
    );
}

#[tokio::test]
async fn upkeep_counts_what_the_model_answered_did_not_answer_and_garbled() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    let inbox = inbox(&home, Some(&model));
    let counts = |run: fgbudget_inbox::Maintained| (run.answered, run.unanswered, run.unusable);

    // Down: two transactions, each counted, and none answered.
    model.fail(Some(503));
    home.enter("2026-03-05", -1234, Some("Pelican Grocery"), None)
        .await;
    home.enter("2026-03-06", -2200, Some("Heron Hardware"), None)
        .await;
    let down = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!(counts(down), (0, 2, 0));

    // Back: both are asked again and answered.
    model.fail(None);
    says(&model, FOOD, 85);
    let back = inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!(counts(back), (2, 0, 0));

    // Prose past the retries is unusable, not unanswered.
    model.garble("category_choice", 3);
    home.enter("2026-03-07", -900, Some("Osprey Office"), None)
        .await;
    let garbled = inbox.maintain(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(counts(garbled), (0, 0, 1));
    // It is asked about again at the next run, and after that nothing is left to ask.
    let again = inbox.maintain(FILE, at("2026-03-13")).await.unwrap();
    assert_eq!(counts(again), (1, 0, 0));
    let quiet = inbox.maintain(FILE, at("2026-03-14")).await.unwrap();
    assert_eq!(counts(quiet), (0, 0, 0));
}

/// An inbox whose model is asked about `batch_size` transactions a request.
fn batching_inbox(home: &Home, model: &FakeModel, batch_size: usize) -> Inbox {
    let endpoint = Endpoint::parse(&model.url()).unwrap();
    let mut settings = ModelSettings::new(endpoint, "invented-model");
    settings.batch_size = batch_size;
    let categorizer = Categorizer::new(reqwest::Client::new(), settings).unwrap();
    Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        Some(categorizer),
        InboxSettings::default(),
    )
    .unwrap()
}

async fn enter_many(home: &Home, count: usize) -> Vec<String> {
    let mut entered = Vec::new();
    for index in 0..count {
        let payee = format!("Invented Shop {index}");
        entered.push(home.enter("2026-03-05", -1234, Some(&payee), None).await);
    }
    entered
}

#[tokio::test]
async fn every_uncategorized_transaction_gets_an_item_over_successive_runs() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 92);
    let inbox = batching_inbox(&home, &model, 8);
    enter_many(&home, 130).await;

    // Each run passes over what already has a settled item and asks about at most 50 more.
    let mut calls = 0;
    for (day, opened) in [(10, 50), (11, 50), (12, 30)] {
        let done = inbox.maintain(FILE, at(&format!("2026-03-{day}"))).await;
        let done = done.unwrap();
        assert_eq!(
            (done.opened, done.answered, done.skipped),
            (opened, opened, 0)
        );
        let asked = model.calls("category_choices") + model.calls("category_choice");
        assert!(asked - calls <= 7, "{asked} after {calls}");
        calls = asked;
    }
    let view = inbox.inbox(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(view.counts.categorize, 130);

    // Nothing is left to open, and nothing settled is asked about again.
    let quiet = inbox.maintain(FILE, at("2026-03-13")).await.unwrap();
    assert_eq!((quiet.opened, quiet.answered), (0, 0));
    assert_eq!(
        model.calls("category_choices") + model.calls("category_choice"),
        calls
    );
}

#[tokio::test]
async fn a_model_that_is_down_does_not_keep_later_transactions_out_of_the_inbox() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    model.fail(Some(503));
    let inbox = batching_inbox(&home, &model, 1);
    enter_many(&home, 130).await;

    // The unsettled items are asked about again only in the room new ones leave.
    let mut open = 0;
    for day in 10..13 {
        let done = inbox.maintain(FILE, at(&format!("2026-03-{day}"))).await;
        open += done.unwrap().opened;
    }
    assert_eq!(open, 130);
}

#[tokio::test]
async fn batching_twenty_transactions_eight_a_request_asks_the_model_three_times() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 92);
    let inbox = batching_inbox(&home, &model, 8);
    enter_many(&home, 20).await;

    let done = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((done.opened, done.answered, done.unanswered), (20, 20, 0));
    assert_eq!(model.calls("category_choices"), 3);
    assert_eq!(model.calls("category_choice"), 0);
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!(view.counts.categorize, 20);
    for item in &view.items {
        let ItemKind::Categorize {
            suggestion: Some(suggestion),
        } = &item.kind
        else {
            panic!("{:?}", item.kind);
        };
        assert_eq!(suggestion.category_id, FOOD);
    }
}

#[tokio::test]
async fn batching_one_a_request_asks_about_each_transaction_alone_as_before() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 92);
    let inbox = batching_inbox(&home, &model, 1);
    enter_many(&home, 5).await;
    let done = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((done.opened, done.answered), (5, 5));
    assert_eq!(model.calls("category_choice"), 5);
    assert_eq!(model.calls("category_choices"), 0);
}

#[tokio::test]
async fn batching_an_item_the_reply_leaves_out_is_asked_alone_and_a_strange_id_is_ignored() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    // The single question's answer differs, so each suggestion shows which reply made it.
    says(&model, PETS, 85);
    let many = json!({"choices": [
        {"id": "t1", "category": FOOD, "confidence": 90, "reason": "Food"},
        {"id": "t1", "category": PETS, "confidence": 10, "reason": "Named twice"},
        {"id": "t9", "category": FOOD, "confidence": 99, "reason": "Nobody asked"},
        {"id": "t3", "category": "not-a-category", "confidence": 99, "reason": "Made up"},
    ]});
    model.reply("category_choices", many);
    let inbox = batching_inbox(&home, &model, 8);
    let entered = enter_many(&home, 3).await;

    let done = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((done.opened, done.answered), (3, 3));
    assert_eq!(model.calls("category_choices"), 1);
    // Only the second transaction was missing from the reply.
    assert_eq!(model.calls("category_choice"), 1);
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let suggested = |transaction: &String| {
        let item = view
            .items
            .iter()
            .find(|item| &item.transaction.id == transaction)
            .unwrap();
        match &item.kind {
            ItemKind::Categorize { suggestion } => suggestion
                .as_ref()
                .map(|suggestion| suggestion.category_id.clone()),
            other => panic!("{other:?}"),
        }
    };
    let found: Vec<Option<String>> = entered.iter().map(suggested).collect();
    // The scan lists transactions in the budget's own order, so compare as a set.
    let mut found: Vec<String> = found.into_iter().map(Option::unwrap_or_default).collect();
    found.sort();
    assert_eq!(found, [String::new(), FOOD.to_owned(), PETS.to_owned()]);
}

#[tokio::test]
async fn batching_a_reply_that_is_not_json_falls_back_to_one_question_each() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 92);
    model.reply("category_choices", json!({"choices": []}));
    model.garble("category_choices", 1);
    let inbox = batching_inbox(&home, &model, 8);
    enter_many(&home, 4).await;
    let done = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((done.opened, done.answered, done.unusable), (4, 4, 0));
    assert_eq!(model.calls("category_choices"), 1);
    assert_eq!(model.calls("category_choice"), 4);
}

#[tokio::test]
async fn change_a_transaction_left_without_its_category_is_asked_about_again() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (transaction, item) = asked(&home, &inbox, "Pelican Grocery").await;
    let answer = Resolution::Categorize {
        category_id: PETS.to_owned(),
        always: false,
    };
    inbox
        .resolve(FILE, &item, answer, at("2026-03-10"))
        .await
        .unwrap();
    assert_eq!(inbox.counts(FILE).await.unwrap().total, 0);

    // The category is deleted in a client, which leaves its transactions without one.
    home.delete_category(PETS, at("2026-03-11")).await;
    assert_eq!(home.transaction(&transaction).await.unwrap().category, None);
    let again = inbox.maintain(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(again.opened, 1, "{again:?}");
    let view = inbox.inbox(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.items[0].id, item);
    assert_eq!(view.items[0].transaction.id, transaction);
}

#[tokio::test]
async fn change_a_suggestion_never_replaces_a_category_chosen_elsewhere() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, PETS, 92);
    let inbox = inbox(&home, Some(&model));
    let (transaction, item) = asked(&home, &inbox, "Harbor Vet").await;

    // Filed on a phone before the worker's next pass closes the item.
    home.categorize(&transaction, Some(FOOD), at("2026-03-10"))
        .await;
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    assert!(view.items.is_empty(), "{:?}", view.items);
    let accepted = inbox.accept(FILE, &[item], at("2026-03-10")).await.unwrap();
    assert_eq!(accepted, 0);
    assert_eq!(
        home.transaction(&transaction)
            .await
            .unwrap()
            .category
            .as_deref(),
        Some(FOOD)
    );
    assert_eq!(inbox.counts(FILE).await.unwrap().total, 0);
}

#[tokio::test]
async fn merge_keeps_a_hand_entered_transfer_whole() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    home.account("savings", "Savings", at("2026-03-02")).await;
    let entered = home.transfer("2026-03-04", -4000, "savings").await;
    let bank = home
        .enter("2026-03-05", -4500, Some("Harbor Transfer"), None)
        .await;
    let pair = DuplicatePair {
        bank_transaction: bank.clone(),
        entered_transaction: entered,
        is_transfer: false,
    };
    let opened = inbox.open_duplicates(FILE, &[pair], at("2026-03-10")).await;
    assert_eq!(opened.unwrap(), 1);
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let item = view.items[0].id.clone();

    inbox
        .resolve(FILE, &item, Resolution::Merge, at("2026-03-11"))
        .await
        .unwrap();
    // The pair entered by hand is gone; the bank's row is the transfer, at the bank's amount.
    let rows = home.transactions().await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let kept = rows.iter().find(|row| row.id == bank).unwrap();
    let half = rows.iter().find(|row| row.id != bank).unwrap();
    assert_eq!(kept.transfer_account.as_deref(), Some("savings"));
    assert_eq!(kept.transfer_id.as_deref(), Some(half.id.as_str()));
    assert_eq!(
        (half.account.as_deref(), half.amount),
        (Some("savings"), 4500)
    );
}

#[tokio::test]
async fn change_a_pair_the_bank_confirmed_as_two_purchases_is_never_merged() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (bank, entered, item) = duplicate(&home, &inbox).await;

    // A later sync merges the entered one's own bank row into it.
    let own = Imported {
        imported_id: Some("T-7".to_owned()),
        ..Imported::default()
    };
    let changes = set_imported(&entered, &own).unwrap();
    home.apply(&changes, at("2026-03-12")).await;
    let cleared = TransactionEdit {
        cleared: Some(true),
        ..TransactionEdit::default()
    };
    home.edit(&entered, &cleared, at("2026-03-12")).await;

    let view = inbox.inbox(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(view.counts.duplicates, 0, "{:?}", view.items);
    let merged = inbox
        .resolve(FILE, &item, Resolution::Merge, at("2026-03-12"))
        .await;
    assert!(matches!(merged, Err(InboxError::NotFound(_))), "{merged:?}");
    assert!(home.transaction(&entered).await.is_some());
    assert!(home.transaction(&bank).await.is_some());
    inbox.maintain(FILE, at("2026-03-13")).await.unwrap();
    assert_eq!(inbox.counts(FILE).await.unwrap().duplicates, 0);
}

/// Hides a category, as a person does in a client.
async fn hide(home: &Home, category: &str, day: &str) {
    let changes = {
        let mut lease = home.budgets.lock(&FileId::parse(FILE).unwrap()).await;
        let budget = lease.budget(&home.file, millis_of(at(day))).await.unwrap();
        set_category_hidden(budget.db(), category, true)
            .await
            .unwrap()
    };
    home.apply(&changes, at(day)).await;
}

/// An income category beside the fixture's two expense ones.
async fn income_category(home: &Home) -> &'static str {
    let (day, id) = ("2026-03-02", FileId::parse(FILE).unwrap());
    let group = {
        let mut lease = home.budgets.lock(&id).await;
        let budget = lease.budget(&home.file, millis_of(at(day))).await.unwrap();
        create_category_group(budget.db(), "earnings", "Earnings", true, false)
            .await
            .unwrap()
    };
    home.apply(&group, at(day)).await;
    let category = {
        let mut lease = home.budgets.lock(&id).await;
        let budget = lease.budget(&home.file, millis_of(at(day))).await.unwrap();
        create_category(budget.db(), "wages", "Wages", "earnings", false)
            .await
            .unwrap()
    };
    home.apply(&category, at(day)).await;
    "wages"
}

#[tokio::test]
async fn a_category_hidden_since_is_neither_suggested_nor_taken_in_bulk() {
    let home = Home::new().await;
    for day in ["2026-03-01", "2026-03-02", "2026-03-03"] {
        home.enter(day, -450, Some("Lantern Coffee"), Some(FOOD))
            .await;
    }
    let inbox = inbox(&home, None);
    let (transaction, item) = asked(&home, &inbox, "Lantern Coffee").await;
    hide(&home, FOOD, "2026-03-08").await;

    // The suggestion stored while the category showed is no longer offered or taken.
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!(
        view.items[0].kind,
        ItemKind::Categorize { suggestion: None }
    );
    let taken = inbox.accept(FILE, &[item], at("2026-03-10")).await;
    assert_eq!(taken.unwrap(), 0);
    assert_eq!(home.transaction(&transaction).await.unwrap().category, None);

    // The payee's next transaction opens without it too.
    let next = home
        .enter("2026-03-09", -475, Some("Lantern Coffee"), None)
        .await;
    inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let opened = view.items.iter().find(|item| item.transaction.id == next);
    assert_eq!(
        opened.unwrap().kind,
        ItemKind::Categorize { suggestion: None }
    );
}

#[tokio::test]
async fn a_model_files_a_deposit_under_income_but_never_money_spent() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    let wages = income_category(&home).await;
    says(&model, wages, 95);
    let inbox = inbox(&home, Some(&model));
    let (spent, _) = asked(&home, &inbox, "Pelican Grocery").await;
    let deposit = home
        .enter("2026-03-06", 250_000, Some("Osprey Payroll"), None)
        .await;
    inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!(model.calls("category_choice"), 2);

    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let suggested = |transaction: &str| {
        let item = view
            .items
            .iter()
            .find(|item| item.transaction.id == transaction);
        match &item.unwrap().kind {
            ItemKind::Categorize { suggestion } => {
                suggestion.as_ref().map(|found| found.category_id.clone())
            }
            other => panic!("{other:?}"),
        }
    };
    assert_eq!(suggested(&spent), None);
    assert_eq!(suggested(&deposit).as_deref(), Some(wages));
}

#[tokio::test]
async fn a_garbled_receipt_labelling_is_asked_again_within_the_retries() {
    let (home, model) = (Home::new().await, FakeModel::start().await);
    model.reply(
        "receipt_split",
        json!({"lines": [{"line": 1, "category": FOOD}, {"line": 2, "category": PETS}]}),
    );
    model.garble("receipt_split", 2);
    let inbox = inbox(&home, Some(&model));
    let charge = home
        .enter("2026-03-05", -2350, Some("Pelican Grocery"), Some(FOOD))
        .await;
    let line = |description: &str, amount| ReceiptLineFacts {
        description: description.to_owned(),
        amount,
    };
    let facts = ReceiptFacts {
        receipt_id: "receipt-1".to_owned(),
        merchant: "Pelican Grocery".to_owned(),
        reference: None,
        lines: vec![line("Oat milk", 450), line("Cat food", 1900)],
        total: 2350,
    };
    let opened = inbox.open_receipt(FILE, &charge, facts, at("2026-03-10"));
    assert!(opened.await.unwrap());
    assert_eq!(model.calls("receipt_split"), 3);

    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let ItemKind::Receipt { receipt } = &view.items[0].kind else {
        panic!("{:?}", view.items[0].kind);
    };
    let labels: Vec<Option<&str>> = receipt
        .lines
        .iter()
        .map(|line| line.category_id.as_deref())
        .collect();
    assert_eq!(labels, [Some(FOOD), Some(PETS)]);
}

#[tokio::test]
async fn merge_from_the_inbox_is_recorded_and_splits_apart_into_a_pair_never_asked_again() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (bank, entered, item) = duplicate(&home, &inbox).await;
    let answered = inbox.resolve(FILE, &item, Resolution::Merge, at("2026-03-11"));
    answered.await.unwrap();
    let found = fgbudget_merge::summaries(&home.db, FILE).await.unwrap();
    assert_eq!(found.count(&bank, None), 1);

    let now = fgbudget_writes::now_of(fgbudget_writes::Tz::UTC, at("2026-03-12")).unwrap();
    let file = fgbudget_file_store::FileId::parse(FILE).unwrap();
    {
        let mut lease = home.budgets.lock(&file).await;
        let when = at("2026-03-12");
        let apart =
            fgbudget_merge::split_apart(&home.db, &mut lease, &home.file, now, when, &bank, None);
        assert_eq!(apart.await.unwrap().restored_id, entered);
    }
    assert!(home.transaction(&entered).await.is_some());
    // Either way round, a later sync that finds the two close does not ask again.
    for (first, second) in [(&bank, &entered), (&entered, &bank)] {
        let pair = DuplicatePair {
            bank_transaction: first.clone(),
            entered_transaction: second.clone(),
            is_transfer: false,
        };
        let opened = inbox.open_duplicates(FILE, &[pair], at("2026-03-13")).await;
        assert_eq!(opened.unwrap(), 0);
    }
}

#[tokio::test]
async fn keep_both_is_remembered_whichever_way_round_the_pair_comes_back() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (bank, entered, item) = duplicate(&home, &inbox).await;
    let answered = inbox.resolve(FILE, &item, Resolution::KeepBoth, at("2026-03-11"));
    answered.await.unwrap();
    let pair = DuplicatePair {
        bank_transaction: entered.clone(),
        entered_transaction: bank.clone(),
        is_transfer: false,
    };
    let opened = inbox.open_duplicates(FILE, &[pair], at("2026-03-12")).await;
    assert_eq!(opened.unwrap(), 0);
    let distinct = fgbudget_merge::DistinctPairs::load(&home.db, FILE).await;
    assert!(distinct.unwrap().is_distinct(&bank, &entered));
}

/// A proposed transfer as an open item: the checking side `about`, a row of the card account.
async fn proposed(home: &Home, inbox: &Inbox, about: &str, day: &str) -> (String, String) {
    let other = home.enter_in("card", day, 42_000).await;
    let pair = DuplicatePair {
        bank_transaction: about.to_owned(),
        entered_transaction: other.clone(),
        is_transfer: true,
    };
    let opened = inbox.open_duplicates(FILE, &[pair], at("2026-03-10")).await;
    assert_eq!(opened.unwrap(), 1);
    let view = inbox.inbox(FILE, at("2026-03-10")).await.unwrap();
    let is_about = |item: &&fgbudget_inbox::Item| {
        let link = fgbudget_inbox::MergeKind::Transfer;
        matches!(&item.kind, ItemKind::Duplicate { other: shown, link: kind, .. }
            if shown.id == other && *kind == link)
    };
    let item = view.items.iter().find(is_about).unwrap();
    assert_eq!(item.transaction.id, about);
    (other, item.id.clone())
}

#[tokio::test]
async fn duplicate_item_for_a_transfer_links_on_merge_and_keep_both_remembers_the_pair() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    home.account("card", "Card", at("2026-03-01")).await;
    let out = home
        .enter("2026-03-04", -42_000, Some("Card Autopay"), Some(FOOD))
        .await;
    // Not this one: a person says so, and it is never asked about or offered again.
    let (wrong, item) = proposed(&home, &inbox, &out, "2026-03-05").await;
    let answered = inbox.resolve(FILE, &item, Resolution::KeepBoth, at("2026-03-05"));
    answered.await.unwrap();
    let distinct = fgbudget_merge::DistinctPairs::load(&home.db, FILE).await;
    assert!(distinct.unwrap().is_distinct(&out, &wrong));
    assert!(home.transaction(&out).await.unwrap().transfer_id.is_none());

    let (back, item) = proposed(&home, &inbox, &out, "2026-03-06").await;
    assert_eq!(inbox.counts(FILE).await.unwrap().duplicates, 1);
    let answered = inbox.resolve(FILE, &item, Resolution::Merge, at("2026-03-11"));
    answered.await.unwrap();
    // Both rows stay, as the two halves of one transfer.
    let first = home.transaction(&out).await.unwrap();
    let second = home.transaction(&back).await.unwrap();
    assert_eq!(first.transfer_id.as_deref(), Some(back.as_str()));
    assert_eq!(second.transfer_id.as_deref(), Some(out.as_str()));
    assert_eq!(first.transfer_account.as_deref(), Some("card"));
    assert_eq!((first.amount, first.category.as_deref()), (-42_000, None));
    assert_eq!(home.transactions().await.len(), 3);
    assert_eq!(inbox.counts(FILE).await.unwrap().total, 0);
    let found = fgbudget_merge::summaries(&home.db, FILE).await.unwrap();
    assert_eq!(
        found.kind(&back, Some(&out)),
        Some(fgbudget_merge::Kind::Transfer)
    );
    let again = inbox.resolve(FILE, &item, Resolution::Merge, at("2026-03-12"));
    assert!(matches!(again.await, Err(InboxError::NotFound(_))));
}

#[tokio::test]
async fn duplicate_item_for_a_transfer_closes_when_a_row_became_a_transfer_elsewhere() {
    let home = Home::new().await;
    let inbox = inbox(&home, None);
    home.account("card", "Card", at("2026-03-01")).await;
    let out = home.enter("2026-03-04", -42_000, None, None).await;
    let (back, item) = proposed(&home, &inbox, &out, "2026-03-05").await;
    let (later, _) = proposed(&home, &inbox, &out, "2026-03-06").await;
    let answered = inbox.resolve(FILE, &item, Resolution::Merge, at("2026-03-11"));
    answered.await.unwrap();
    // The checking row is one half of a transfer now: the other proposal is void.
    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    assert!(view.items.iter().all(|item| item.transaction.id != out));
    let run = inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert!(run.closed >= 1, "{run:?}");
    assert!(
        home.transaction(&later)
            .await
            .unwrap()
            .transfer_id
            .is_none()
    );
    assert_eq!(
        home.transaction(&back)
            .await
            .unwrap()
            .transfer_id
            .as_deref(),
        Some(out.as_str())
    );
}

#[tokio::test]
async fn upkeep_logs_one_warning_a_run_with_reason_counts_and_no_payee() {
    use fgbudget_logging::{Level, LogBuffer, LogQuery};

    let (home, model) = (Home::new().await, FakeModel::start().await);
    let inbox = inbox(&home, Some(&model));
    let buffer = Arc::new(LogBuffer::new(10_000, 16 * 1024 * 1024));
    let _capture = fgbudget_logging::capture(buffer.clone());
    // The inbox's own lines since the last look, oldest first. No line of the server's,
    // at any level, may name a payee.
    let said = || {
        let mut lines = buffer.search(&LogQuery::default(), 0, 10_000).0;
        lines.retain(|line| line.target.starts_with("fgbudget"));
        for line in &lines {
            let fields = serde_json::to_string(&line.fields).unwrap();
            for payee in ["Pelican", "Heron", "Osprey"] {
                let is_named = line.message.contains(payee) || fields.contains(payee);
                assert!(!is_named, "a payee was logged: {} {fields}", line.message);
            }
        }
        lines.retain(|line| line.target.starts_with("fgbudget_inbox"));
        lines.reverse();
        buffer.set_limits(0, 0);
        buffer.set_limits(10_000, 16 * 1024 * 1024);
        lines
    };

    // Down: every transaction fails, and the run says so once.
    model.fail(Some(503));
    home.enter("2026-03-05", -1234, Some("Pelican Grocery"), None)
        .await;
    home.enter("2026-03-06", -2200, Some("Heron Hardware"), None)
        .await;
    let down = inbox.maintain(FILE, at("2026-03-10")).await.unwrap();
    assert_eq!((down.asked(), down.unanswered, down.suggested), (2, 2, 0));
    let lines = said();
    let warnings: Vec<_> = lines
        .iter()
        .filter(|line| line.level >= Level::Warn)
        .collect();
    let [warning] = &warnings[..] else {
        panic!("one run is one warning: {lines:?}");
    };
    assert_eq!(warning.message, "categorizer replies rejected");
    assert_eq!(warning.fields["model"], "invented-model");
    assert_eq!(warning.fields["model_asked"], 2);
    assert_eq!(warning.fields["model_unanswered"], 2);
    assert_eq!(warning.fields["model_unusable"], 0);
    let each = lines
        .iter()
        .filter(|line| line.message == "the categorizer did not answer");
    assert_eq!(each.filter(|line| line.level == Level::Debug).count(), 2);

    // Back: nothing is rejected, so nothing is warned about.
    model.fail(None);
    says(&model, FOOD, 85);
    let back = inbox.maintain(FILE, at("2026-03-11")).await.unwrap();
    assert_eq!(back.asked(), 2);
    assert_eq!(back.accepted + back.declined + back.unfit, back.answered);
    let lines = said();
    let warned = lines.iter().any(|line| line.level >= Level::Warn);
    assert_eq!(warned, back.unfit > 0, "{lines:?}");

    // Prose past the retries: each reply at debug with its reason, the count as one warning.
    model.garble("category_choice", 3);
    home.enter("2026-03-07", -900, Some("Osprey Office"), None)
        .await;
    let garbled = inbox.maintain(FILE, at("2026-03-12")).await.unwrap();
    assert_eq!(garbled.unusable, 1);
    let lines = said();
    let gave_up = lines
        .iter()
        .find(|line| line.message == "the categorizer gave no usable reply")
        .unwrap_or_else(|| panic!("the refused reply has no line: {lines:?}"));
    assert_eq!(gave_up.level, Level::Debug);
    assert_eq!(gave_up.fields["reason"], "malformed");
    let warnings = lines.iter().filter(|line| line.level >= Level::Warn);
    assert_eq!(warnings.count(), 1, "{lines:?}");
}

#[tokio::test]
async fn rescan_uses_reference_added_after_the_original_suggestion() {
    use fgbudget_reference::{
        ContextSettings, ContextSource, Lifespan, NewDocument, Source, clean_text, insert_document,
    };
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 92);
    let source = ContextSource::new(
        home.db.clone(),
        ContextSettings {
            context_chars: 1500,
            expiring_days: 3,
            dates: Default::default(),
        },
    );
    let inbox = inbox(&home, Some(&model)).with_reference(source);
    let (transaction, item) = asked(&home, &inbox, "Pelican Grocery").await;
    let text = "Pelican Grocery 2026-03-05 12.34 bird seed";
    insert_document(
        &home.db,
        FILE,
        NewDocument {
            title: "Order details".to_owned(),
            source: Source::Paste,
            file_name: None,
            text: clean_text(text, 1000).unwrap(),
            lifespan: Lifespan::Forever,
            context_terms: fgbudget_reference::clean_terms(&["Pelican".to_owned()]).unwrap(),
            created_by: None,
        },
        50,
        at("2026-03-10"),
    )
    .await
    .unwrap();
    says(&model, PETS, 95);
    let done = inbox.rescan(FILE, &[item], at("2026-03-11")).await.unwrap();
    assert_eq!(done.refreshed, 1);
    assert!(model.last_user_message().unwrap().contains("bird seed"));
    let view = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    let ItemKind::Categorize {
        suggestion: Some(suggestion),
    } = &view.items[0].kind
    else {
        panic!("missing suggestion")
    };
    assert_eq!(suggestion.category_id, PETS);
    assert!(
        home.transaction(&transaction)
            .await
            .unwrap()
            .category
            .is_none()
    );
}

#[tokio::test]
async fn rescan_does_not_replace_an_answer_accepted_while_model_is_working() {
    use std::time::Duration;
    let (home, model) = (Home::new().await, FakeModel::start().await);
    says(&model, FOOD, 92);
    let inbox = inbox(&home, Some(&model));
    let (transaction, item) = asked(&home, &inbox, "Pelican Grocery").await;
    model.stall(Some(Duration::from_millis(150)));
    says(&model, PETS, 95);
    let ids = vec![item.clone()];
    let rescan = inbox.rescan(FILE, &ids, at("2026-03-11"));
    let accept = async {
        tokio::time::sleep(Duration::from_millis(40)).await;
        inbox
            .resolve(
                FILE,
                &item,
                Resolution::Categorize {
                    category_id: FOOD.to_owned(),
                    always: false,
                },
                at("2026-03-11"),
            )
            .await
            .unwrap();
    };
    let (done, ()) = tokio::join!(rescan, accept);
    let done = done.unwrap();
    assert_eq!(done.refreshed, 0);
    assert_eq!(
        done.skipped,
        vec![(item, fgbudget_inbox::RescanSkip::Changed)]
    );
    assert_eq!(
        home.transaction(&transaction)
            .await
            .unwrap()
            .category
            .as_deref(),
        Some(FOOD)
    );
    assert_eq!(
        inbox
            .inbox(FILE, at("2026-03-11"))
            .await
            .unwrap()
            .counts
            .total,
        0
    );
}

#[tokio::test]
async fn named_items_are_found_however_many_newer_ones_wait() {
    use fgbudget_queries::{MAX_INBOX_ITEMS, NewInboxItem, open_inbox_item};

    let home = Home::new().await;
    let inbox = inbox(&home, None);
    let (_, oldest) = asked(&home, &inbox, "Pelican Grocery").await;
    // Newer items about transactions the budget no longer has fill the newest listing.
    for index in 0..MAX_INBOX_ITEMS {
        let newer = NewInboxItem {
            file_id: FILE.to_owned(),
            kind: Kind::Categorize,
            transaction_id: format!("gone-{index}"),
            other_id: String::new(),
            payload: "{}".to_owned(),
        };
        open_inbox_item(&home.db, newer, at("2026-03-11"))
            .await
            .unwrap();
    }
    let listed = inbox.inbox(FILE, at("2026-03-11")).await.unwrap();
    assert!(listed.items.iter().all(|item| item.id != oldest));
    let ids = [oldest.clone(), "no-such-item".to_owned()];
    let named = inbox.named(FILE, &ids, at("2026-03-11")).await.unwrap();
    let found: Vec<&str> = named.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(found, [oldest.as_str()]);
}
