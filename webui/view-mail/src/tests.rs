use fgbudget_webui_model::{
    Date, MailActions, MailBulkAction, MailBulkDone, MailCondition, MailConditionKind,
    MailIgnoredBy, MailMessage, MailPatch, MailReader, MailReason, MailRule, MailRulePatch,
    MailSkip, MailSource, MailState,
};

use crate::edit_draft::EditDraft;
use crate::paste::PasteDraft;
use crate::rule_draft::{RuleDraft, sentence};
use crate::rules::rules_words;
use crate::words::{
    bulk_words, by_day, count_line, is_ignorable, is_rereadable, is_restorable, received_day,
    reread_words, source_words, state_words, unix_of,
};

fn day(text: &str) -> Date {
    text.parse().unwrap()
}

fn message(id: &str, received_at: &str, state: MailState) -> MailMessage {
    MailMessage {
        id: id.to_owned(),
        received_at: received_at.to_owned(),
        sender: Some("orders@lanternshop.example.test".to_owned()),
        sender_name: Some("Lantern Shop".to_owned()),
        forwarder: Some("robin@example.test".to_owned()),
        recipient: None,
        subject: "Your order".to_owned(),
        state,
        reason: None,
        ignored_by: None,
        merchant: Some("Lantern Shop".to_owned()),
        amount: Some(-4_250),
        date: Some(day("2026-11-14")),
        order_number: None,
        merchant_by: Some(MailSource::Pattern),
        amount_by: Some(MailSource::Pattern),
        date_by: None,
        payee_id: None,
        category_id: None,
        account_id: None,
        transaction_id: None,
        proposal_id: None,
        rule_id: None,
        attachments: 0,
    }
}

fn condition(kind: MailConditionKind, value: &str) -> MailCondition {
    MailCondition {
        kind,
        value: value.to_owned(),
    }
}

#[test]
fn times_read_with_zones_and_fractions() {
    let noon = day("2026-11-15").unix() + 12 * 3_600;
    assert_eq!(unix_of("2026-11-15T12:00:00Z"), Some(noon));
    assert_eq!(unix_of("2026-11-15T12:00:00.250Z"), Some(noon));
    assert_eq!(unix_of("2026-11-15T14:30:00+02:30"), Some(noon));
    assert_eq!(unix_of("2026-11-15T07:00:00-05:00"), Some(noon));
    assert_eq!(unix_of("yesterday"), None);
    let late = message("m", "2026-11-15T23:59:59Z", MailState::Pending);
    assert_eq!(received_day(&late), Some(day("2026-11-15")));
}

#[test]
fn messages_group_under_their_day_in_list_order() {
    let rows = [
        message("a", "2026-11-16T09:00:00Z", MailState::Attention),
        message("b", "2026-11-16T08:00:00Z", MailState::Matched),
        message("c", "2026-11-14T08:00:00Z", MailState::Ignored),
    ];
    let days = by_day(&rows, day("2026-11-16"));
    let shape: Vec<(String, usize)> = days
        .iter()
        .map(|(label, held)| (label.clone(), held.len()))
        .collect();
    assert_eq!(
        shape,
        [
            ("Today, Mon Nov 16".to_owned(), 2),
            ("Sat Nov 14".to_owned(), 1)
        ]
    );
}

#[test]
fn state_words_say_why_and_who() {
    let mut waiting = message("a", "2026-11-16T09:00:00Z", MailState::Attention);
    waiting.reason = Some(MailReason::NoAccount);
    assert_eq!(state_words(&waiting), "No account to put it in");
    let mut ignored = message("b", "2026-11-16T09:00:00Z", MailState::Ignored);
    ignored.ignored_by = Some(MailIgnoredBy::Person);
    assert_eq!(state_words(&ignored), "Ignored by a person");
    let matched = message("c", "2026-11-16T09:00:00Z", MailState::Matched);
    assert_eq!(state_words(&matched), "Matched");
    assert_eq!(source_words(Some(MailSource::Model)), "Model");
    assert_eq!(source_words(None), "");
}

#[test]
fn actions_fit_only_the_messages_the_server_takes_them_for() {
    let waiting = message("a", "2026-11-16T09:00:00Z", MailState::Attention);
    let matched = message("b", "2026-11-16T09:00:00Z", MailState::Matched);
    let mut by_person = message("c", "2026-11-16T09:00:00Z", MailState::Ignored);
    by_person.ignored_by = Some(MailIgnoredBy::Person);
    let mut refused = by_person.clone();
    refused.ignored_by = Some(MailIgnoredBy::Refused);
    let mut by_rule = by_person.clone();
    by_rule.ignored_by = Some(MailIgnoredBy::Rule);
    assert!(is_ignorable(&waiting) && !is_ignorable(&matched) && !is_ignorable(&by_person));
    assert!(is_restorable(&by_person) && !is_restorable(&by_rule) && !is_restorable(&waiting));
    assert!(is_rereadable(&waiting) && is_rereadable(&by_rule));
    assert!(!is_rereadable(&matched) && !is_rereadable(&refused));
}

#[test]
fn lines_and_toasts_count_messages() {
    assert_eq!(count_line(1, false), "1 message");
    assert_eq!(count_line(14, false), "14 messages");
    assert_eq!(count_line(50, true), "The first 50");
    let skipped = MailSkip {
        id: "m".to_owned(),
        reason: "already ignored".to_owned(),
    };
    let done = MailBulkDone {
        changed: 2,
        skipped: vec![skipped],
    };
    assert_eq!(
        bulk_words(MailBulkAction::Ignore, &done),
        "Ignored 2 messages, 1 left as they were"
    );
    let one = MailBulkDone {
        changed: 1,
        skipped: Vec::new(),
    };
    assert_eq!(
        bulk_words(MailBulkAction::Delete, &one),
        "Deleted 1 message"
    );
    assert_eq!(
        bulk_words(MailBulkAction::Reprocess, &one),
        "Read 1 message again"
    );
    assert_eq!(reread_words(&one), "Read again");
    assert_eq!(reread_words(&done), "Not read again. already ignored");
    assert_eq!(rules_words(1), "1 rule");
    assert_eq!(rules_words(3), "3 rules");
}

#[test]
fn a_rule_made_from_a_message_names_its_sender_and_subject() {
    let from = message("a", "2026-11-16T09:00:00Z", MailState::Attention);
    let draft = RuleDraft::of_message(&from);
    assert_eq!(draft.name, "From Lantern Shop");
    assert_eq!(
        draft.conditions,
        [
            condition(
                MailConditionKind::SenderIs,
                "orders@lanternshop.example.test"
            ),
            condition(MailConditionKind::SubjectContains, "Your order"),
        ]
    );
    let mut nameless = from.clone();
    nameless.sender = None;
    nameless.subject = " ".to_owned();
    let draft = RuleDraft::of_message(&nameless);
    assert_eq!(
        draft.conditions,
        [condition(MailConditionKind::SenderIs, "")]
    );
    assert_eq!(draft.input(), Err("Fill in every condition"));
}

#[test]
fn a_rule_draft_checks_and_sends_only_what_changed() {
    let mut draft = RuleDraft::blank();
    assert_eq!(draft.input(), Err("Enter a name"));
    draft.name = "Vet".to_owned();
    draft.conditions = vec![condition(
        MailConditionKind::SenderIs,
        " billing@vet.example.test ",
    )];
    draft.category_id = "cat-pets".to_owned();
    draft.reader = MailReader::Model;
    let input = draft.input().unwrap();
    assert_eq!(input.conditions[0].value, "billing@vet.example.test");
    assert_eq!(input.actions.category_id.as_deref(), Some("cat-pets"));
    for _ in 0..12 {
        draft.add_condition();
    }
    assert_eq!(draft.conditions.len(), 10);
    let rule = MailRule {
        id: "r".to_owned(),
        name: "Vet".to_owned(),
        position: 0,
        conditions: input.conditions.clone(),
        actions: input.actions.clone(),
        created_at: String::new(),
        updated_at: String::new(),
    };
    let mut same = RuleDraft::of_rule(&rule);
    assert_eq!(same.patch(&rule).unwrap(), MailRulePatch::default());
    same.ignore = true;
    let patch = same.patch(&rule).unwrap();
    assert_eq!(patch.name, None);
    assert_eq!(
        patch.actions,
        Some(MailActions {
            ignore: true,
            ..MailActions::default()
        })
    );
}

#[test]
fn a_rule_reads_as_a_sentence() {
    let conditions = [
        condition(MailConditionKind::SenderIs, "billing@vet.example.test"),
        condition(MailConditionKind::SubjectContains, "invoice"),
    ];
    let actions = MailActions {
        category_id: Some("cat-pets".to_owned()),
        reader: MailReader::Model,
        ..MailActions::default()
    };
    let name_of = |id: &str| match id {
        "cat-pets" => "Pets".to_owned(),
        other => other.to_owned(),
    };
    assert_eq!(
        sentence(&conditions, &actions, name_of),
        "When the sender is \"billing@vet.example.test\" and the subject contains \"invoice\", \
         file it under Pets, read it with the model."
    );
    let ignore = MailActions {
        ignore: true,
        ..MailActions::default()
    };
    assert_eq!(
        sentence(&conditions[1..], &ignore, name_of),
        "When the subject contains \"invoice\", ignore it."
    );
}

#[test]
fn an_edit_keeps_the_sign_and_sends_only_changes() {
    let held = message("a", "2026-11-16T09:00:00Z", MailState::Attention);
    let mut draft = EditDraft::of_message(&held);
    assert_eq!((draft.amount.as_str(), draft.is_money_in), ("42.50", false));
    assert_eq!(draft.patch(&held).unwrap(), MailPatch::default());
    draft.amount = "45".to_owned();
    draft.merchant = " ".to_owned();
    draft.account_id = "acct-checking".to_owned();
    let patch = draft.patch(&held).unwrap();
    assert_eq!(patch.amount, Some(-4_500));
    assert_eq!(patch.merchant.as_deref(), Some(""));
    assert_eq!(patch.account_id.as_deref(), Some("acct-checking"));
    draft.is_money_in = true;
    assert_eq!(draft.patch(&held).unwrap().amount, Some(4_500));
    draft.amount = String::new();
    assert_eq!(draft.patch(&held), Err("Enter the amount"));
    draft.amount = "1".to_owned();
    draft.date = "14 Nov".to_owned();
    assert_eq!(draft.patch(&held), Err("A day is written YYYY-MM-DD"));
}

#[test]
fn a_paste_needs_text_and_at_most_one_address() {
    let mut draft = PasteDraft::default();
    assert_eq!(draft.input(), Err("Paste the message's text"));
    draft.text = "Total 12.00".to_owned();
    draft.sender = "two words@example.test".to_owned();
    assert_eq!(draft.input(), Err("A sender is one email address"));
    draft.sender = " shop@example.test ".to_owned();
    let input = draft.input().unwrap();
    assert_eq!(input.sender.as_deref(), Some("shop@example.test"));
    draft.sender = String::new();
    assert_eq!(draft.input().unwrap().sender, None);
}
