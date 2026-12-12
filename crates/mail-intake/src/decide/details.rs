use fgbudget_mail::Message;
use fgbudget_mail_read::Reading;

const MAX_LINES: usize = 30;

/// The details a transaction tied to a message is given when it has none: what the message
/// says it is, as text.
pub(crate) fn details_text(message: &Message, reading: &Reading) -> String {
    let mut text = format!("From mail: {}", message.subject);
    if let Some(merchant) = &reading.merchant {
        text.push_str(&format!("\n{}", merchant.value));
    }
    if let Some(order) = &reading.order_number {
        text.push_str(&format!("\nOrder {}", order.value));
    }
    for line in reading.lines.iter().take(MAX_LINES) {
        let sign = if line.amount < 0 { "-" } else { "" };
        let cents = line.amount.unsigned_abs();
        text.push_str(&format!(
            "\n{}  {sign}{}.{:02}",
            line.text,
            cents / 100,
            cents % 100
        ));
    }
    text
}
