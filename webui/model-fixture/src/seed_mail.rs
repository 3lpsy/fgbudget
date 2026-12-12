//! The household's received mail: a message in every state and for every reason, three
//! rules, and the details of two transactions. Every name, address and shop is invented.
use crate::mail_rows::{MailRow, MailRuleRow};
use crate::seed_mail_messages::messages;
use crate::state::State;
use fgbudget_webui_model::{
    Date, MailActions, MailAttachment, MailCondition, MailConditionKind, MailLine, MailMessage,
    MailReader, MailReason, MailSource, MailState,
};

/// Where the household forwards its mail.
const ADDRESS: &str = "home@inbox.example.test";
const FORWARDER: &str = "robin@example.test";
const RULES_AT: &str = "2026-10-02T09:00:00Z";

/// Who sent a message: the address and the name beside it, either of them empty.
pub(super) type Sender = (&'static str, &'static str);

/// A message that has not been read: who, when and the subject, nothing else.
pub(super) fn arrived(id: &str, at: &str, from: Sender, subject: &str) -> MailMessage {
    let given = |text: &str| Some(text.to_owned()).filter(|text| !text.is_empty());
    MailMessage {
        id: id.to_owned(),
        received_at: at.to_owned(),
        sender: given(from.0),
        sender_name: given(from.1),
        forwarder: Some(FORWARDER.to_owned()),
        recipient: Some(ADDRESS.to_owned()),
        subject: subject.to_owned(),
        state: MailState::Pending,
        reason: None,
        ignored_by: None,
        merchant: None,
        amount: None,
        date: None,
        order_number: None,
        merchant_by: None,
        amount_by: None,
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

/// What the patterns read of a message: its sender's name as the merchant, the amount and
/// the November day.
pub(super) fn read(message: MailMessage, amount: Option<i64>, day: u8) -> MailMessage {
    let by = Some(MailSource::Pattern);
    MailMessage {
        merchant: message.sender_name.clone(),
        merchant_by: by,
        amount,
        amount_by: amount.and(by),
        date: Some(Date::clamped(2026, 11, day)),
        date_by: by,
        ..message
    }
}

pub(super) fn waiting(message: MailMessage, reason: MailReason) -> MailMessage {
    MailMessage {
        state: MailState::Attention,
        reason: Some(reason),
        ..message
    }
}

pub(super) fn tied(message: MailMessage, state: MailState, transaction: &str) -> MailMessage {
    MailMessage {
        state,
        transaction_id: Some(transaction.to_owned()),
        ..message
    }
}

pub(super) fn row(message: MailMessage, text: Option<&str>) -> MailRow {
    MailRow {
        message,
        text: text.map(str::to_owned),
        lines: Vec::new(),
        attachments: Vec::new(),
        candidates: Vec::new(),
    }
}

pub(super) fn lines(read: &[(&str, i64)]) -> Vec<MailLine> {
    let each = read.iter().map(|(text, amount)| MailLine {
        text: (*text).to_owned(),
        amount: *amount,
    });
    each.collect()
}

/// One file that came with a message; only a PDF or an image is kept.
pub(super) fn attachment(name: &str, content_type: &str, size: u64) -> Vec<MailAttachment> {
    let is_kept = content_type == "application/pdf" || content_type.starts_with("image/");
    vec![MailAttachment {
        index: 0,
        name: name.to_owned(),
        content_type: content_type.to_owned(),
        size,
        is_kept,
    }]
}

fn condition(kind: MailConditionKind, value: &str) -> MailCondition {
    MailCondition {
        kind,
        value: value.to_owned(),
    }
}

pub(super) fn rule(
    id: &str,
    name: &str,
    conditions: Vec<MailCondition>,
    actions: MailActions,
) -> MailRuleRow {
    MailRuleRow {
        id: id.to_owned(),
        name: name.to_owned(),
        conditions,
        actions,
        created_at: RULES_AT.to_owned(),
        updated_at: RULES_AT.to_owned(),
    }
}

fn rules() -> Vec<MailRuleRow> {
    let newsletters = vec![condition(MailConditionKind::SubjectContains, "newsletter")];
    let bramble = vec![condition(
        MailConditionKind::SenderEndsWith,
        "bramble.example.test",
    )];
    let vet = vec![
        condition(
            MailConditionKind::SenderIs,
            "billing@orchardvet.example.test",
        ),
        condition(MailConditionKind::SubjectContains, "invoice"),
    ];
    let ignore = MailActions {
        ignore: true,
        ..MailActions::default()
    };
    let on_card = MailActions {
        category_id: Some("cat-hobbies".to_owned()),
        account_id: Some("acct-credit".to_owned()),
        reader: MailReader::Patterns,
        ..MailActions::default()
    };
    let by_model = MailActions {
        category_id: Some("cat-pets".to_owned()),
        reader: MailReader::Model,
        ..MailActions::default()
    };
    vec![
        rule("mrule-newsletters", "Newsletters", newsletters, ignore),
        rule(
            "mrule-bramble",
            "Bramble Books on the card",
            bramble,
            on_card,
        ),
        rule("mrule-vet", "Vet invoices", vet, by_model),
    ]
}

/// Received mail for the household. A person wrote the details of one matched transaction.
pub(super) fn seed_mail(state: &mut State) {
    state.mail.address = Some(ADDRESS.to_owned());
    state.mail.rules = rules();
    state.mail.messages = messages(state);
    let note = "Trail socks and a rain shell for the hike.\nReturn window ends 2026-12-15.";
    let at = "2026-11-15T19:02:00Z".to_owned();
    state.mail.set_details("tx-parcelbay-1", note, at);
}
