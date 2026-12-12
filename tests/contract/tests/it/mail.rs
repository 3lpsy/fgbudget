//! MailApi: with received mail off every read answers empty and every write is refused; on,
//! pasted messages are matched, assigned, made into transactions and taken back, set aside
//! and restored, sorted by rules, and a transaction keeps its details.

use crate::common::{UNKNOWN, account, entry, ledger, today};
use fgbudget_contract::{Client, Household};
use fgbudget_webui_model::{
    BackendError, BudgetApi, BudgetInput, MailActions, MailApi, MailBulkAction, MailBulkInput,
    MailCondition, MailConditionKind, MailDetail, MailIgnoredBy, MailQuery, MailReason, MailRule,
    MailRuleInput, MailRulePatch, MailRuleTest, MailState, MailStoreInput, PageRequest,
    SettingsApi, TransactionApi,
};

/// A server with mail as `config` says, the owner's key and the owner signed in, both with a
/// new budget open. Every mail write is a person's, so most of them go through `person`.
async fn household(config: &'static str) -> (Household, Client, Client) {
    let household = Household::start_with(|_| config.to_owned()).await;
    let key = household.key("ada", false).await;
    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let budget = key.create_budget(input).await.unwrap();
    key.open_budget(&budget.id);
    let person = household.session("ada").await;
    person.open_budget(&budget.id);
    (household, key, person)
}

async fn on() -> (Household, Client, Client) {
    household("[mail]\nenabled = true\naddress = \"home@inbox.example.test\"\n").await
}

fn pasted(sender: &str, text: &str) -> MailStoreInput {
    MailStoreInput {
        subject: "Your receipt".to_owned(),
        sender: Some(sender.to_owned()),
        text: text.to_owned(),
    }
}

async fn paste(client: &Client, sender: &str, text: &str) -> MailDetail {
    client.paste_mail(pasted(sender, text)).await.unwrap()
}

/// One transaction of `amount` entered today, its id.
async fn spent(client: &Client, account_id: &str, payee: &str, amount: i64) -> String {
    let input = entry(today(client), account_id, payee, None, amount);
    client.create_transaction(input).await.unwrap().id
}

fn bulk(ids: &[&str], action: MailBulkAction) -> MailBulkInput {
    MailBulkInput {
        ids: ids.iter().map(|id| (*id).to_owned()).collect(),
        action,
    }
}

fn condition(kind: MailConditionKind, value: &str) -> MailCondition {
    MailCondition {
        kind,
        value: value.to_owned(),
    }
}

#[tokio::test]
async fn mail_off_reads_empty_and_refuses_writes() {
    let (_household, key, person) = household("").await;
    assert!(!key.about().await.unwrap().features.mail);
    let summary = key.mail_summary().await.unwrap();
    assert!(!summary.enabled);
    assert_eq!(summary.total(), 0);
    let page = key
        .mail_page(MailQuery::default(), PageRequest::first(10))
        .await
        .unwrap();
    assert!(page.items.is_empty() && page.next.is_none());
    let rules = key.mail_rules_page(PageRequest::first(10)).await.unwrap();
    assert!(rules.items.is_empty() && rules.next.is_none());
    assert_eq!(
        key.mail_message(UNKNOWN).await,
        Err(BackendError::FeatureDisabled)
    );
    let refused = person
        .paste_mail(pasted("shop@example.test", "Total: 5.00"))
        .await;
    assert_eq!(refused, Err(BackendError::FeatureDisabled));
    let ignored = person
        .bulk_mail(bulk(&[UNKNOWN], MailBulkAction::Ignore))
        .await;
    assert_eq!(ignored, Err(BackendError::FeatureDisabled));
    let everyday = account(&key, "Everyday", 100_000).await;
    let tx = spent(&key, &everyday.id, "Northwind Grocer", -5_200).await;
    let details = key.transaction_details(&tx).await.unwrap();
    assert_eq!((details.text.as_str(), details.mail_id), ("", None));
    let kept = key
        .set_transaction_details(&tx, "Two lamps".to_owned())
        .await;
    assert_eq!(kept, Err(BackendError::FeatureDisabled));
}

#[tokio::test]
async fn mail_paste_matches_the_one_transaction_it_is_about() {
    let (_household, key, person) = on().await;
    let summary = key.mail_summary().await.unwrap();
    assert!(summary.enabled);
    assert_eq!(summary.address.as_deref(), Some("home@inbox.example.test"));
    let everyday = account(&key, "Everyday", 100_000).await;
    let tx = spent(&key, &everyday.id, "Northwind Grocer", -5_200).await;
    let text = "Thank you for shopping\nTotal: 52.00\n";
    let read = paste(&person, "receipts@northwind.example.test", text).await;
    let message = &read.message;
    assert_eq!(message.state, MailState::Matched);
    assert_eq!(
        (message.amount, message.transaction_id.as_deref()),
        (Some(-5_200), Some(&*tx))
    );
    let id = message.id.clone();
    assert_eq!(key.mail_message(&id).await.unwrap().message, read.message);
    let page = key
        .mail_page(MailQuery::default(), PageRequest::first(10))
        .await
        .unwrap();
    assert_eq!(page.items, std::slice::from_ref(&read.message));
    let matched = MailQuery {
        state: Some(MailState::Matched),
        search: "northwind".to_owned(),
    };
    let found = key
        .mail_page(matched, PageRequest::first(10))
        .await
        .unwrap();
    assert_eq!(found.items.len(), 1);
    assert_eq!(key.mail_summary().await.unwrap().matched, 1);
    let row = ledger(&key)
        .await
        .into_iter()
        .find(|row| row.id == tx)
        .unwrap();
    assert_eq!(row.mail_id.as_deref(), Some(&*id));
    let details = key.transaction_details(&tx).await.unwrap();
    assert_eq!(details.mail_id.as_deref(), Some(&*id));
}

#[tokio::test]
async fn mail_assign_settles_several_matches_and_moves_a_match() {
    let (_household, key, person) = on().await;
    let everyday = account(&key, "Everyday", 100_000).await;
    let first = spent(&key, &everyday.id, "Harbor Cafe", -1_800).await;
    let second = spent(&key, &everyday.id, "Harbor Cafe", -1_800).await;
    let read = paste(
        &person,
        "hello@harborcafe.example.test",
        "Two coffees\nTotal: 18.00",
    )
    .await;
    assert_eq!(read.message.reason, Some(MailReason::SeveralMatches));
    assert_eq!(read.candidates.len(), 2);
    let id = read.message.id;
    let refused = key.assign_mail(&id, &first).await;
    assert_eq!(refused, Err(BackendError::Forbidden));
    let assigned = person.assign_mail(&id, &first).await.unwrap();
    assert_eq!(assigned.message.state, MailState::Matched);
    assert_eq!(assigned.message.transaction_id.as_deref(), Some(&*first));
    let moved = person.assign_mail(&id, &second).await.unwrap();
    assert_eq!(moved.message.transaction_id.as_deref(), Some(&*second));
    let gone = person.assign_mail(&id, "no-such-transaction").await;
    assert_eq!(gone, Err(BackendError::NotFound));
}

#[tokio::test]
async fn mail_create_and_undo_are_a_persons() {
    let (_household, key, person) = on().await;
    let everyday = account(&key, "Everyday", 100_000).await;
    let read = paste(
        &person,
        "orders@kestrel.example.test",
        "Order K-5521\nTotal: 42.99",
    )
    .await;
    assert_eq!(read.message.state, MailState::Attention);
    assert_eq!(read.message.reason, Some(MailReason::NoMatch));
    let id = read.message.id;
    let homeless = person.create_from_mail(&id).await;
    assert!(matches!(homeless, Err(BackendError::Conflict(_))));
    assert_eq!(
        key.set_mail_account(Some(everyday.id.clone())).await,
        Err(BackendError::Forbidden)
    );
    person
        .set_mail_account(Some(everyday.id.clone()))
        .await
        .unwrap();
    let summary = key.mail_summary().await.unwrap();
    assert_eq!(summary.account_id.as_deref(), Some(&*everyday.id));
    assert_eq!(
        key.create_from_mail(&id).await,
        Err(BackendError::Forbidden)
    );
    let made = person.create_from_mail(&id).await.unwrap();
    assert_eq!(made.message.state, MailState::Created);
    assert!(made.is_undoable);
    let tx = made.message.transaction_id.clone().unwrap();
    assert_eq!(
        made.transaction.as_ref().map(|tied| tied.amount),
        Some(-4_299)
    );
    let row = ledger(&key)
        .await
        .into_iter()
        .find(|row| row.id == tx)
        .unwrap();
    assert_eq!(
        (row.amount, row.account_id.as_str()),
        (-4_299, &*everyday.id)
    );
    assert_eq!(row.mail_id.as_deref(), Some(&*id));
    assert_eq!(key.undo_mail(&id).await, Err(BackendError::Forbidden));
    let undone = person.undo_mail(&id).await.unwrap();
    assert_eq!(undone.message.state, MailState::Attention);
    assert_eq!(undone.message.reason, Some(MailReason::Undone));
    assert!(ledger(&key).await.iter().all(|row| row.id != tx));
    assert!(matches!(
        person.undo_mail(&id).await,
        Err(BackendError::Conflict(_))
    ));
    person.set_mail_account(None).await.unwrap();
    assert_eq!(key.mail_summary().await.unwrap().account_id, None);
}

#[tokio::test]
async fn mail_bulk_sets_aside_restores_and_deletes() {
    let (_household, key, person) = on().await;
    let everyday = account(&key, "Everyday", 100_000).await;
    spent(&key, &everyday.id, "Greenway Market", -2_150).await;
    let matched = paste(&person, "till@greenway.example.test", "Total: 21.50").await;
    let waiting = paste(
        &person,
        "news@tidewater.example.test",
        "Thanks for your order",
    )
    .await;
    assert_eq!(waiting.message.reason, Some(MailReason::NoAmount));
    let (matched, waiting) = (matched.message.id, waiting.message.id);
    let ignore = bulk(
        &[waiting.as_str(), matched.as_str()],
        MailBulkAction::Ignore,
    );
    assert_eq!(
        key.bulk_mail(ignore.clone()).await,
        Err(BackendError::Forbidden)
    );
    let done = person.bulk_mail(ignore).await.unwrap();
    assert_eq!(done.changed, 1);
    assert_eq!(
        done.changed_of(&[waiting.clone(), matched.clone()]),
        std::slice::from_ref(&waiting)
    );
    let set_aside = key.mail_message(&waiting).await.unwrap().message;
    assert_eq!(set_aside.state, MailState::Ignored);
    assert_eq!(set_aside.ignored_by, Some(MailIgnoredBy::Person));
    let restore = bulk(&[waiting.as_str()], MailBulkAction::Restore);
    let restored = person.bulk_mail(restore).await.unwrap();
    assert_eq!((restored.changed, restored.skipped.len()), (1, 0));
    let back = key.mail_message(&waiting).await.unwrap().message;
    assert_eq!(
        (back.state, back.reason),
        (MailState::Attention, Some(MailReason::NoAmount))
    );
    let delete = bulk(&[waiting.as_str()], MailBulkAction::Delete);
    let deleted = person.bulk_mail(delete).await.unwrap();
    assert_eq!(deleted.changed, 1);
    assert_eq!(
        key.mail_message(&waiting).await,
        Err(BackendError::NotFound)
    );
    person.delete_mail(&matched).await.unwrap();
    assert_eq!(key.mail_summary().await.unwrap().total(), 0);
}

#[tokio::test]
async fn mail_rules_sort_mail_in_their_order() {
    let (_household, key, person) = on().await;
    let news = MailRuleInput {
        name: "Newsletters".to_owned(),
        conditions: vec![condition(
            MailConditionKind::SenderIs,
            "news@lantern.example.test",
        )],
        actions: MailActions {
            ignore: true,
            ..MailActions::default()
        },
        position: None,
    };
    assert_eq!(
        key.create_mail_rule(news.clone()).await,
        Err(BackendError::Forbidden)
    );
    let news = person.create_mail_rule(news).await.unwrap();
    let vet = MailRuleInput {
        name: "Vet invoices".to_owned(),
        conditions: vec![condition(MailConditionKind::SubjectContains, "invoice")],
        ..MailRuleInput::default()
    };
    let vet = person.create_mail_rule(vet).await.unwrap();
    let names = |page: Vec<MailRule>| page.into_iter().map(|rule| rule.name).collect::<Vec<_>>();
    let listed = key
        .mail_rules_page(PageRequest::first(10))
        .await
        .unwrap()
        .items;
    assert_eq!(names(listed), ["Newsletters", "Vet invoices"]);
    person.move_mail_rule(&vet.id, 0).await.unwrap();
    let listed = key
        .mail_rules_page(PageRequest::first(10))
        .await
        .unwrap()
        .items;
    assert_eq!(names(listed), ["Vet invoices", "Newsletters"]);
    let patch = MailRulePatch {
        name: Some("Lantern news".to_owned()),
        ..MailRulePatch::default()
    };
    assert_eq!(
        person.update_mail_rule(&news.id, patch).await.unwrap().name,
        "Lantern news"
    );
    let read = paste(&person, "news@lantern.example.test", "Our autumn catalogue").await;
    assert_eq!(read.message.ignored_by, Some(MailIgnoredBy::Rule));
    let test = MailRuleTest {
        conditions: vec![
            condition(MailConditionKind::SenderEndsWith, "lantern.example.test"),
            condition(MailConditionKind::SubjectContains, "invoice"),
        ],
        message_id: read.message.id.clone(),
    };
    let tried = key.test_mail_rule(test).await.unwrap();
    assert_eq!(
        (tried.is_match, tried.conditions),
        (false, vec![true, false])
    );
    person.delete_mail_rule(&news.id).await.unwrap();
    let listed = key
        .mail_rules_page(PageRequest::first(10))
        .await
        .unwrap()
        .items;
    assert_eq!(names(listed), ["Vet invoices"]);
    assert_eq!(key.mail_summary().await.unwrap().rules, 1);
}

#[tokio::test]
async fn mail_details_are_kept_replaced_and_removed() {
    let (_household, key, _person) = on().await;
    let everyday = account(&key, "Everyday", 100_000).await;
    let tx = spent(&key, &everyday.id, "Lantern Shop", -8_000).await;
    let empty = key.transaction_details(&tx).await.unwrap();
    assert_eq!((empty.text.as_str(), empty.updated_at), ("", None));
    let text = "Two lamps\nOrder L-77".to_owned();
    let kept = key
        .set_transaction_details(&tx, text.clone())
        .await
        .unwrap();
    assert_eq!(kept.text, text);
    assert!(kept.updated_at.is_some());
    assert_eq!(key.transaction_details(&tx).await.unwrap(), kept);
    let long = "x".repeat(20_001);
    let refused = key.set_transaction_details(&tx, long).await;
    assert!(matches!(refused, Err(BackendError::Invalid(_))));
    let gone = key
        .set_transaction_details(&tx, String::new())
        .await
        .unwrap();
    assert_eq!((gone.text.as_str(), gone.updated_at), ("", None));
    let missing = key.transaction_details(UNKNOWN).await;
    assert_eq!(missing, Err(BackendError::NotFound));
}
