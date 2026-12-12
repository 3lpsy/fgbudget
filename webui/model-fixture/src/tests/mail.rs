//! Received mail on the pretend server: the household's seed, the pipeline a pasted message
//! runs, the writes a person makes and takes back, the rules, and a server with it off.
use super::{everything, now};
use crate::FixtureBackend;
use fgbudget_webui_model::{
    BackendError, Id, MailApi, MailBulkAction, MailBulkInput, MailCondition, MailConditionKind,
    MailMessage, MailPatch, MailQuery, MailReason, MailRuleInput, MailRuleTest, MailSource,
    MailState, MailStoreInput, PageRequest, SettingsApi, TransactionApi, TransactionQuery,
};

fn listed(backend: &FixtureBackend, state: Option<MailState>) -> Vec<MailMessage> {
    let query = MailQuery {
        state,
        search: String::new(),
    };
    let mut found = Vec::new();
    let mut request = Some(PageRequest::first(40));
    while let Some(asked) = request {
        let page = now(backend.mail_page(query.clone(), asked.clone())).unwrap();
        request = asked.following(&page);
        found.extend(page.items);
    }
    found
}

fn mail_of(backend: &FixtureBackend, transaction: &str) -> Option<Id> {
    let rows = now(backend.transactions(TransactionQuery::default(), everything())).unwrap();
    rows.items
        .into_iter()
        .find(|row| row.id == transaction)?
        .mail_id
}

fn paste(backend: &FixtureBackend, sender: &str, text: &str) -> MailMessage {
    let input = MailStoreInput {
        subject: "Your receipt".to_owned(),
        sender: Some(sender.to_owned()),
        text: text.to_owned(),
    };
    now(backend.paste_mail(input)).unwrap().message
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

#[test]
fn mail_fixture_seeds_every_state_with_its_links() {
    let backend = FixtureBackend::default();
    let summary = now(backend.mail_summary()).unwrap();
    let counts = (
        summary.attention,
        summary.pending,
        summary.matched,
        summary.created,
    );
    assert_eq!(
        (counts, summary.ignored, summary.rules),
        ((6, 1, 3, 1), 3, 3)
    );
    assert!(summary.enabled && summary.address.is_some());
    let all = listed(&backend, None);
    assert_eq!(all.len(), 14);
    assert!(
        all.windows(2)
            .all(|pair| pair[0].received_at >= pair[1].received_at)
    );
    assert_eq!(
        mail_of(&backend, "tx-parcelbay-1").as_deref(),
        Some("mail-parcelbay")
    );
    assert_eq!(
        mail_of(&backend, "tx-mail-bramble").as_deref(),
        Some("mail-bramble")
    );
    let several = now(backend.mail_message("mail-saffron")).unwrap();
    assert_eq!(several.candidates.len(), 2);
    let made = now(backend.mail_message("mail-bramble")).unwrap();
    assert!(made.is_undoable);
    let details = now(backend.transaction_details("tx-mail-bramble")).unwrap();
    assert!(details.text.contains("Order 7731"));
}

#[test]
fn mail_fixture_reads_a_pasted_message_as_the_server_does() {
    let backend = FixtureBackend::default();
    let one = paste(
        &backend,
        "fuel@northwind.example.test",
        "Pump 4\nTotal: 52.00",
    );
    assert_eq!(one.state, MailState::Matched);
    assert_eq!(one.transaction_id.as_deref(), Some("tx-northwind-2"));
    let two = paste(
        &backend,
        "hello@cafe.example.test",
        "Two coffees\nTotal 18.00",
    );
    assert_eq!(two.reason, Some(MailReason::SeveralMatches));
    let none = paste(
        &backend,
        "news@shop.example.test",
        "Our autumn catalogue is here",
    );
    assert_eq!(
        (none.state, none.reason),
        (MailState::Attention, Some(MailReason::NoAmount))
    );
    let homeless = paste(&backend, "a@kiosk.example.test", "Total 3.21");
    assert_eq!(homeless.reason, Some(MailReason::NoMatch));
    let empty = MailStoreInput::default();
    assert!(matches!(
        now(backend.paste_mail(empty)),
        Err(BackendError::Invalid(_))
    ));
}

#[test]
fn mail_fixture_makes_and_takes_back_a_transaction() {
    let backend = FixtureBackend::default();
    let refused = now(backend.create_from_mail("mail-kestrel"));
    assert!(matches!(refused, Err(BackendError::Conflict(_))));
    now(backend.set_mail_account(Some("acct-checking".to_owned()))).unwrap();
    let made = now(backend.create_from_mail("mail-kestrel")).unwrap();
    assert_eq!(made.message.state, MailState::Created);
    let transaction = made.message.transaction_id.unwrap();
    assert_eq!(
        mail_of(&backend, &transaction).as_deref(),
        Some("mail-kestrel")
    );
    let undone = now(backend.undo_mail("mail-kestrel")).unwrap();
    assert_eq!(undone.message.reason, Some(MailReason::Undone));
    let gone = now(backend.transaction_details(&transaction));
    assert_eq!(gone, Err(BackendError::NotFound));
    let again = now(backend.undo_mail("mail-kestrel"));
    assert!(matches!(again, Err(BackendError::Conflict(_))));
}

#[test]
fn mail_fixture_assigns_one_candidate_and_refuses_a_second_tie() {
    let backend = FixtureBackend::default();
    let assigned = now(backend.assign_mail("mail-saffron", "tx-saffron-entered")).unwrap();
    assert_eq!(assigned.message.state, MailState::Matched);
    assert!(assigned.candidates.is_empty());
    let taken = now(backend.assign_mail("mail-copper", "tx-saffron-entered"));
    assert!(matches!(taken, Err(BackendError::Conflict(_))));
    let patch = MailPatch {
        amount: Some(-1_000),
        merchant: Some("Copper Kettle".to_owned()),
        ..MailPatch::default()
    };
    let edited = now(backend.update_mail("mail-copper", patch))
        .unwrap()
        .message;
    assert_eq!(edited.amount, Some(-1_000));
    assert_eq!(edited.amount_by, Some(MailSource::Person));
}

#[test]
fn mail_fixture_ignores_restores_and_skips_with_reasons() {
    let backend = FixtureBackend::default();
    let ids = ["mail-tidewater", "mail-vet", "mail-parcelbay"];
    let done = now(backend.bulk_mail(bulk(&ids, MailBulkAction::Ignore))).unwrap();
    assert_eq!(done.changed, 2);
    assert_eq!(done.skipped.len(), 1);
    assert_eq!(done.skipped[0].id, "mail-parcelbay");
    let back = done.changed_of(&bulk(&ids, MailBulkAction::Ignore).ids);
    now(backend.bulk_mail(MailBulkInput {
        ids: back,
        action: MailBulkAction::Restore,
    }))
    .unwrap();
    let tidewater = now(backend.mail_message("mail-tidewater")).unwrap().message;
    assert_eq!(tidewater.state, MailState::Attention);
    let vet = now(backend.mail_message("mail-vet")).unwrap().message;
    assert_eq!(vet.state, MailState::Pending);
    let gone = now(backend.bulk_mail(bulk(&["mail-delivery"], MailBulkAction::Delete))).unwrap();
    assert_eq!(gone.changed, 1);
    let read = now(backend.mail_message("mail-delivery"));
    assert_eq!(read, Err(BackendError::NotFound));
}

#[test]
fn mail_fixture_orders_tests_and_deletes_rules() {
    let backend = FixtureBackend::default();
    let input = MailRuleInput {
        name: "Kestrel orders".to_owned(),
        conditions: vec![condition(
            MailConditionKind::SenderEndsWith,
            "kestrel.example.test",
        )],
        position: Some(0),
        ..MailRuleInput::default()
    };
    let made = now(backend.create_mail_rule(input)).unwrap();
    assert_eq!(made.position, 0);
    now(backend.move_mail_rule(&made.id, 99)).unwrap();
    let rules = now(backend.mail_rules_page(PageRequest::first(50)))
        .unwrap()
        .items;
    assert_eq!(
        rules.last().map(|rule| rule.id.as_str()),
        Some(made.id.as_str())
    );
    let test = MailRuleTest {
        conditions: vec![
            condition(MailConditionKind::SenderIs, "orders@kestrel.example.test"),
            condition(MailConditionKind::SubjectMatches, "^invoice"),
        ],
        message_id: "mail-kestrel".to_owned(),
    };
    let held = now(backend.test_mail_rule(test)).unwrap();
    assert_eq!(held.conditions, vec![true, false]);
    assert!(!held.is_match);
    let none = MailRuleInput {
        name: "Nothing".to_owned(),
        ..MailRuleInput::default()
    };
    assert!(matches!(
        now(backend.create_mail_rule(none)),
        Err(BackendError::Invalid(_))
    ));
    now(backend.delete_mail_rule(&made.id)).unwrap();
    let after = now(backend.mail_rules_page(PageRequest::first(50)))
        .unwrap()
        .items;
    assert_eq!(after.len(), 3);
}

#[test]
fn mail_fixture_answers_empty_and_refuses_while_off() {
    let backend = FixtureBackend::without_features();
    assert!(!now(backend.about()).unwrap().features.mail);
    let summary = now(backend.mail_summary()).unwrap();
    assert!(!summary.enabled);
    assert!(listed(&backend, None).is_empty());
    let read = now(backend.mail_message("mail-parcelbay"));
    assert_eq!(read, Err(BackendError::FeatureDisabled));
    let write = now(backend.bulk_mail(bulk(&["mail-copper"], MailBulkAction::Ignore)));
    assert_eq!(write, Err(BackendError::FeatureDisabled));
    let rows = now(backend.transactions(TransactionQuery::default(), everything())).unwrap();
    let first = rows.items.first().map(|row| row.id.clone()).unwrap();
    let details = now(backend.transaction_details(&first)).unwrap();
    assert_eq!((details.text.as_str(), details.mail_id), ("", None));
}

#[test]
fn mail_fixture_pages_the_large_household() {
    let backend = FixtureBackend::large();
    assert_eq!(listed(&backend, None).len(), 314);
    let rules = now(backend.mail_rules_page(PageRequest::first(500)))
        .unwrap()
        .items;
    assert_eq!(rules.len(), 63);
}
