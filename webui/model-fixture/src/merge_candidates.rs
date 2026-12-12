//! Which transactions may be the same purchase as another, likeliest first.
use crate::state::{Outcome, State, TxRow};
use fgbudget_webui_model::{BackendError, MergeCandidate, MergeCandidates, MergeKind, MergeSource};

/// The server's defaults: `merge.amount_tolerance_percent` and `merge.window_days`.
pub(super) const TOLERANCE_PERCENT: i64 = 20;
pub(super) const WINDOW_DAYS: i64 = 5;
const MOST: usize = 20;
/// The rows of the invented household that someone entered in an Actual client.
const FROM_A_PHONE: [&str; 1] = ["tx-saffron-entered"];

pub(super) fn days_apart(one: &TxRow, other: &TxRow) -> i64 {
    (one.date.days() - other.date.days()).abs()
}

fn amount_off(one: &TxRow, other: &TxRow) -> i64 {
    (one.amount - other.amount).abs()
}

pub(super) fn larger(one: &TxRow, other: &TxRow) -> i64 {
    one.amount.abs().max(other.amount.abs()).max(1)
}

/// How far the sizes of money out and money in are apart.
pub(super) fn size_off(one: &TxRow, other: &TxRow) -> i64 {
    (one.amount.abs() - other.amount.abs()).abs()
}

/// What a bank writes on a payment between two accounts.
const PAYMENT_WORDS: [&str; 8] = [
    "payment",
    "pymt",
    "pmt",
    "transfer",
    "xfer",
    "autopay",
    "auto pay",
    "thank you",
];

pub(super) fn is_transfer_text(text: &str) -> bool {
    let text = text.to_lowercase();
    PAYMENT_WORDS.iter().any(|word| text.contains(word))
}

impl State {
    /// Whether the two may be the halves of one transfer: plain rows of two open accounts,
    /// money out against money in of about the same size, days apart at most.
    pub(super) fn is_transfer_twin(&self, asked: &TxRow, row: &TxRow) -> bool {
        let is_plain = |side: &TxRow| {
            side.peer_id.is_none()
                && side.transfer_account_id.is_none()
                && side.splits.is_empty()
                && !side.reconciled
                && !self.is_closed(&side.account_id)
        };
        is_plain(asked)
            && is_plain(row)
            && row.account_id != asked.account_id
            && row.amount.signum() * asked.amount.signum() == -1
            && size_off(asked, row) * 100 <= larger(asked, row) * TOLERANCE_PERCENT
            && days_apart(asked, row) <= WINDOW_DAYS
            && !self.merges.is_apart(&asked.id, &row.id)
    }

    pub(super) fn is_confirmation_peer(&self, asked: &TxRow, row: &TxRow) -> bool {
        asked.amount.checked_neg() == Some(row.amount) && self.is_transfer_twin(asked, row)
    }

    /// At most 75, and up to 100 only for the one twin of an uncategorized payment.
    fn twin_score(&self, asked: &TxRow, row: &TxRow, is_only: bool) -> u8 {
        let payee = asked.payee_id.as_deref().and_then(|id| self.payee_name(id));
        let is_payment = is_transfer_text(&payee.unwrap_or_default());
        let most = if is_only && is_payment && asked.category_id.is_none() {
            100
        } else {
            75
        };
        let lost = size_off(asked, row) * 100 / larger(asked, row) * 2 + days_apart(asked, row) * 8;
        u8::try_from((most - lost).clamp(1, 100)).unwrap_or(1)
    }

    fn is_bank_row(&self, row: &TxRow) -> bool {
        self.imported.contains(&row.id)
    }

    /// Whether `row` may be a second record of `asked`: its own account, the same direction of
    /// money, close in amount and day. `asked` may be one half of a transfer.
    fn is_duplicate(&self, asked: &TxRow, row: &TxRow) -> bool {
        // Two cleared bank transactions are two purchases.
        let is_two_purchases = [asked, row]
            .iter()
            .all(|side| side.cleared && self.is_bank_row(side));
        row.id != asked.id
            && row.account_id == asked.account_id
            && (row.amount < 0) == (asked.amount < 0)
            && !row.reconciled
            && row.peer_id.is_none()
            && amount_off(asked, row) * 100 <= larger(asked, row) * TOLERANCE_PERCENT
            && days_apart(asked, row) <= WINDOW_DAYS
            && !self.merges.is_apart(&asked.id, &row.id)
            && !is_two_purchases
    }

    fn is_candidate(&self, asked: &TxRow, row: &TxRow) -> bool {
        asked.peer_id.is_none() && self.is_duplicate(asked, row)
    }

    /// 100 for an equal amount on the same day, one from a bank and one from a person, with no
    /// differing payee; less for each way the two differ.
    fn score(&self, asked: &TxRow, row: &TxRow) -> u8 {
        let is_one_from_a_bank = self.is_bank_row(asked) != self.is_bank_row(row);
        let is_other_payee =
            asked.payee_id.is_some() && row.payee_id.is_some() && asked.payee_id != row.payee_id;
        let lost = amount_off(asked, row) * 100 / larger(asked, row) * 2
            + days_apart(asked, row) * 8
            + if is_one_from_a_bank { 0 } else { 10 }
            + if is_other_payee { 15 } else { 0 };
        u8::try_from((100 - lost).clamp(1, 100)).unwrap_or(1)
    }

    pub fn merge_candidates(&self, id: &str) -> Outcome<MergeCandidates> {
        self.candidates(id, false)
    }

    pub fn transfer_candidates(&self, id: &str) -> Outcome<MergeCandidates> {
        self.candidates(id, true)
    }

    fn candidates(&self, id: &str, transfers_only: bool) -> Outcome<MergeCandidates> {
        let asked = self
            .transactions
            .iter()
            .find(|row| row.id == id)
            .ok_or(BackendError::NotFound)?;
        let twins: Vec<&TxRow> = self
            .transactions
            .iter()
            .filter(|row| {
                if transfers_only {
                    self.is_confirmation_peer(asked, row)
                } else {
                    self.is_transfer_twin(asked, row)
                }
            })
            .collect();
        // The other half of an asked transfer: its account's rows are offered against it.
        let half = asked.peer_id.as_deref().and_then(|id| self.row(id).ok());
        let offered = |row: &TxRow, link: MergeKind, score: u8, amount_off: i64| MergeCandidate {
            transaction: self.transaction(row),
            source: if self.is_bank_row(row) {
                MergeSource::Bank
            } else if FROM_A_PHONE.contains(&row.id.as_str()) {
                MergeSource::Phone
            } else {
                MergeSource::Manual
            },
            score,
            amount_off,
            days_apart: u32::try_from(days_apart(asked, row)).unwrap_or(u32::MAX),
            counterpart: half.is_some_and(|half| half.account_id == row.account_id),
            link,
        };
        let same = self
            .transactions
            .iter()
            .filter(|row| self.is_candidate(asked, row))
            .map(|row| {
                let score = self.score(asked, row);
                offered(row, MergeKind::Merge, score, amount_off(asked, row))
            });
        let halves = twins.iter().copied().map(|row| {
            let score = self.twin_score(asked, row, twins.len() == 1);
            offered(row, MergeKind::Transfer, score, size_off(asked, row))
        });
        let across = half.into_iter().flat_map(|half| {
            let rows = self.transactions.iter();
            // A split-apart remembers the pair by the transfer that was asked about.
            let found = rows.filter(move |row| {
                self.is_duplicate(half, row) && !self.merges.is_apart(&asked.id, &row.id)
            });
            found.map(move |row| (half, row))
        });
        let across = across.map(|(half, row)| {
            let score = self.score(half, row);
            offered(row, MergeKind::Merge, score, amount_off(half, row))
        });
        let mut items: Vec<MergeCandidate> = same
            .chain(across)
            .chain(halves)
            .filter(|c| !transfers_only || c.link == MergeKind::Transfer)
            .collect();
        items.sort_by_key(|candidate| std::cmp::Reverse(candidate.score));
        if !transfers_only {
            items.truncate(MOST);
        }
        Ok(MergeCandidates { items })
    }
}
