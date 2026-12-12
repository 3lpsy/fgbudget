/// What a bank writes on a move between two accounts. Matched anywhere in a row's payee and
/// bank text, case aside: each says a transfer on its own.
pub const TRANSFER_WORDS: [&str; 7] = [
    "transfer",
    "xfer",
    "autopay",
    "auto pay",
    "thank you",
    "epay",
    "e-pay",
];

/// What a bank writes on a payment. A payment is a transfer only beside one of
/// `PAYMENT_COMPANIONS`: an interest payment or a bill's payment moves nothing between accounts.
pub const PAYMENT_WORDS: [&str; 3] = ["payment", "pymt", "pmt"];

/// Whole words that make a payment one to or from a card or an account.
const PAYMENT_COMPANIONS: [&str; 11] = [
    "to", "from", "card", "crd", "credit", "account", "acct", "ach", "online", "mobile", "received",
];

/// Whole words of money that is earned or charged, never moved, whatever else the text says.
const NOT_TRANSFER: [&str; 5] = ["interest", "fee", "fees", "dividend", "dividends"];

/// Whether a row's payee or bank text reads like a payment to a card or a transfer between
/// accounts. Interest, fees and dividends never do, and the bare word "payment" does not.
pub fn is_transfer_text(text: &str) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if words.iter().any(|word| NOT_TRANSFER.contains(word)) {
        return false;
    }
    if TRANSFER_WORDS.iter().any(|word| text.contains(word)) {
        return true;
    }
    let is_payment = PAYMENT_WORDS.iter().any(|word| text.contains(word));
    is_payment && words.iter().any(|word| PAYMENT_COMPANIONS.contains(word))
}

/// How a bridge starts the payee of a row it took for a transfer.
const TRANSFER_LEADS: [&str; 2] = ["transfer to ", "transfer from "];

/// The plain name of somebody a bridge worded as a transfer: the X of "Transfer to X" or
/// "Transfer from X". None when the payee is not worded so, or when X is one of `own`, the
/// names the budget's own accounts go by: only a move between those is a transfer.
pub fn outside_payee<'a, S: AsRef<str>>(payee: &'a str, own: &[S]) -> Option<&'a str> {
    let payee = payee.trim();
    let name = TRANSFER_LEADS.iter().find_map(|lead| {
        let head = payee.get(..lead.len())?;
        let rest = payee.get(lead.len()..)?.trim();
        (head.eq_ignore_ascii_case(lead) && !rest.is_empty()).then_some(rest)
    })?;
    let is_own = |held: &S| held.as_ref().trim().to_lowercase() == name.to_lowercase();
    (!own.iter().any(is_own)).then_some(name)
}

/// `is_transfer_text` for a payee: a bridge's transfer wording about somebody outside the
/// budget's `own` accounts says a purchase or income, not a transfer.
pub fn is_transfer_payee<S: AsRef<str>>(payee: &str, own: &[S]) -> bool {
    outside_payee(payee, own).is_none() && is_transfer_text(payee)
}
