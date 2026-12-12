//! The fixture's banks: the accounts each connection offers, the same household on a server
//! that has every optional feature switched off, and one whose bank stopped answering.
use crate::mail_rows::MailBook;
use crate::seed::{clock, seed};
use crate::state::{ProviderRow, State};
use fgbudget_webui_model::{Date, SyncState};

fn offered(
    connection: &str,
    external_id: &str,
    name: &str,
    institution: &str,
    balance: Option<i64>,
    account: Option<&str>,
) -> ProviderRow {
    ProviderRow {
        connection_id: connection.into(),
        external_id: external_id.into(),
        name: name.into(),
        institution: Some(institution.into()),
        balance,
        account_id: account.map(Into::into),
        sync_start: account.map(|_| Date::clamped(2026, 8, 18)),
    }
}

/// The one seeded institution whose bank gives a domain.
const MERIDIAN: &str = "Meridian Bank";

/// The domain the bank gives for an institution, for the ones it gives any.
pub(super) fn institution_domain(name: &str) -> Option<String> {
    (name == MERIDIAN).then(|| "meridian.example.test".to_owned())
}

/// What the two seeded connections offer: three linked accounts and one nobody linked. The
/// first connection reaches two institutions, a bank and a card issuer.
pub(super) fn bank_accounts() -> Vec<ProviderRow> {
    let (meridian, kestrel, harborview) = (MERIDIAN, "Kestrel Card", "Harborview Savings");
    vec![
        offered(
            "conn-meridian",
            "MER-1",
            "Everyday Checking",
            meridian,
            Some(294_000),
            Some("acct-checking"),
        ),
        offered(
            "conn-meridian",
            "MER-2",
            "Rewards Card",
            kestrel,
            Some(-111_200),
            Some("acct-credit"),
        ),
        offered(
            "conn-meridian",
            "MER-3",
            "Holiday Club",
            meridian,
            Some(12_500),
            None,
        ),
        offered(
            "conn-harborview",
            "HAR-1",
            "High Yield Savings",
            harborview,
            None,
            Some("acct-savings"),
        ),
    ]
}

/// The bank a newly claimed setup token leads to, and the three accounts it offers.
pub(super) const NEW_BANK: &str = "Larkspur Credit Union";

pub(super) fn new_bank_accounts(connection: &str) -> Vec<ProviderRow> {
    vec![
        offered(
            connection,
            "LARK-1",
            "Daily Checking",
            NEW_BANK,
            Some(184_250),
            None,
        ),
        offered(
            connection,
            "LARK-2",
            "Rainy Day Savings",
            NEW_BANK,
            Some(902_000),
            None,
        ),
        offered(connection, "LARK-3", "Travel Card", NEW_BANK, None, None),
    ]
}

/// The household where no bank feeds anything: every account is kept by hand, nothing was
/// imported, the inbox is empty and nothing is proposed.
pub(super) fn plain() -> State {
    let mut state = seed();
    state.connections.clear();
    state.bank_accounts.clear();
    state.imported.clear();
    state.inbox.clear();
    state.proposals.clear();
    state.recurring.clear();
    state.recurring_suggestions.clear();
    state.mail = MailBook::default();
    state.reference = Default::default();
    for account in &mut state.accounts {
        account.connection_id = None;
    }
    for transaction in &mut state.transactions {
        transaction.pending = false;
    }
    state
}

/// The household whose first connection's last sync failed ten hours after it last worked,
/// with two of its day's requests to the provider left.
pub(super) fn failing() -> State {
    let mut state = seed();
    let now = clock().now;
    if let Some(first) = state.connections.first_mut() {
        first.state = SyncState::Failed;
        first.message = Some("SimpleFIN did not answer in time".into());
        first.last_sync_at = Some(now - 10 * 3_600);
        first.requests_used = 18;
        first.request_frees_at = Some(now + 2 * 3_600);
    }
    state
}
