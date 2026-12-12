//! More received mail than a page holds: 300 messages over the last months in every state
//! and 60 rules, some with names and subjects longer than a row. Worked out from each row's
//! number, so each load is the same.
use crate::mail_rows::{MailRow, MailRuleRow};
use crate::seed::clock;
use crate::seed_mail::{arrived, read, row, rule, waiting};
use crate::state::State;
use fgbudget_webui_model::{
    Date, MailActions, MailCondition, MailConditionKind, MailIgnoredBy, MailMessage, MailReason,
    MailState,
};

const LARGE_MESSAGES: usize = 300;
const LARGE_RULES: usize = 60;
const LONG_SUBJECT: &str = "Your order of the extra large weatherproof garden storage bench \
    with the cedar finish and the matching cushions has shipped";
const REASONS: [MailReason; 5] = [
    MailReason::NoAmount,
    MailReason::NoAccount,
    MailReason::SeveralMatches,
    MailReason::ModelFailed,
    MailReason::Undone,
];

fn message(number: usize) -> MailRow {
    let day = clock().today.days() - 1 - (number / 4) as i64;
    let date = Date::from_days(day);
    let at = format!("{date}T{:02}:{:02}:00Z", number % 24, number % 60);
    let shop = format!("Shop {}", number % 37 + 1);
    let sender = format!("orders@shop{}.example.test", number % 37 + 1);
    let subject = match number {
        3 => LONG_SUBJECT.to_owned(),
        _ => format!("Order {} from {shop}", 40_000 + number),
    };
    let id = format!("mail-large-{number}");
    let fresh = arrived(&id, &at, ("", ""), &subject);
    let fresh = MailMessage {
        sender: Some(sender),
        sender_name: Some(shop),
        ..fresh
    };
    let amount = -((number as i64 % 90 + 1) * 125);
    let message = match number % 6 {
        0 => waiting(read(fresh, None, 1), REASONS[number / 6 % REASONS.len()]),
        1 => MailMessage {
            state: MailState::Ignored,
            ignored_by: Some(MailIgnoredBy::Person),
            ..fresh
        },
        2 => fresh,
        _ => waiting(read(fresh, Some(amount), 1), MailReason::NoAccount),
    };
    // The day the patterns read is the day it came.
    let message = MailMessage {
        date: message.date.map(|_| date),
        ..message
    };
    row(message, Some("Thank you for your order.\nTotal 1.25"))
}

fn mail_rule(number: usize) -> MailRuleRow {
    let condition = MailCondition {
        kind: MailConditionKind::ALL[number % MailConditionKind::ALL.len()],
        value: format!("shop{}.example.test", number + 100),
    };
    let name = match number {
        1 => "Everything from the hardware cooperative on the far side of the river".to_owned(),
        _ => format!("Mail rule {}", number + 1),
    };
    let actions = MailActions {
        ignore: number.is_multiple_of(5),
        ..MailActions::default()
    };
    rule(
        &format!("mrule-large-{number}"),
        &name,
        vec![condition],
        actions,
    )
}

/// Adds the large household's mail after the seeded messages and rules.
pub(super) fn seed_mail_large(state: &mut State) {
    state.mail.messages.extend((0..LARGE_MESSAGES).map(message));
    state.mail.rules.extend((0..LARGE_RULES).map(mail_rule));
}
