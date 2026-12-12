//! What "Link" does for the bank accounts not yet linked: the choices, checked and in order.
use fgbudget_webui_component_kit::Options;
use fgbudget_webui_model::{
    Account, AccountInput, AccountKind, Backend, BackendError, BankLinkInput, Date, ProviderAccount,
};

/// The picker's value for "make a budget account from this one". Empty is "don't link".
pub(crate) const NEW: &str = "+new";

/// What a person chose for one bank account: where it goes and from which day.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Choice {
    pub target: String,
    /// `YYYY-MM-DD`, or empty for the server's default.
    pub start: String,
}

/// One link to make. `account_id` is `None` when the budget account is made first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkStep {
    pub index: usize,
    pub external_id: String,
    pub name: String,
    pub account_id: Option<String>,
    pub sync_start: Option<Date>,
}

/// What a bank account may feed: nothing, a new account, or an open account no bank feeds.
pub(crate) fn targets(accounts: &[Account]) -> Options {
    let fixed = [
        (String::new(), "Don't link".to_owned()),
        (NEW.to_owned(), "Create a new account".to_owned()),
    ];
    let open = accounts
        .iter()
        .filter(|account| !account.closed && account.sync.connection_id.is_none())
        .map(|account| (account.id.clone(), account.name.clone()));
    fixed.into_iter().chain(open).collect()
}

/// The links to make, or why they cannot be: a day that is no date, or one budget account
/// chosen twice.
pub(crate) fn plan(
    offered: &[ProviderAccount],
    choices: &[Choice],
) -> Result<Vec<LinkStep>, String> {
    let mut steps: Vec<LinkStep> = Vec::new();
    for (index, (account, choice)) in offered.iter().zip(choices).enumerate() {
        if account.account_id.is_some() || choice.target.is_empty() {
            continue;
        }
        let sync_start = match choice.start.trim() {
            "" => None,
            text => Some(
                text.parse::<Date>()
                    .map_err(|_| format!("Enter the first day for {} as a date", account.name))?,
            ),
        };
        let account_id = (choice.target != NEW).then(|| choice.target.clone());
        if account_id.is_some() && steps.iter().any(|step| step.account_id == account_id) {
            return Err("Two bank accounts cannot feed the same account".to_owned());
        }
        steps.push(LinkStep {
            index,
            external_id: account.external_id.clone(),
            name: account.name.clone(),
            account_id,
            sync_start,
        });
    }
    Ok(steps)
}

/// A kind for an account made from a bank's, read from its name. It can be changed after.
pub(crate) fn guess_kind(name: &str) -> AccountKind {
    let name = name.to_lowercase();
    if name.contains("card") || name.contains("credit") {
        AccountKind::Credit
    } else if name.contains("saving") {
        AccountKind::Savings
    } else {
        AccountKind::Checking
    }
}

/// A step that did not link, with the budget account it made first if it got that far, so a
/// retry links that account instead of making another.
#[derive(Debug)]
pub(crate) struct Unlinked {
    pub made: Option<String>,
    pub error: BackendError,
}

/// Makes the budget account if the step asks for one, then links. Answers the account linked.
pub(crate) async fn apply(
    backend: &dyn Backend,
    connection_id: &str,
    step: LinkStep,
    is_current: impl Fn() -> bool,
) -> Result<String, Unlinked> {
    let mut made = None;
    let linked = link(backend, connection_id, step, is_current, &mut made).await;
    linked.map_err(|error| Unlinked { made, error })
}

async fn link(
    backend: &dyn Backend,
    connection_id: &str,
    step: LinkStep,
    is_current: impl Fn() -> bool,
    made: &mut Option<String>,
) -> Result<String, BackendError> {
    // Each backend call chooses its budget when submitted, including the link after account creation.
    let ensure_current = || {
        if is_current() {
            Ok(())
        } else {
            Err(BackendError::Conflict(
                "The budget or session changed".into(),
            ))
        }
    };
    ensure_current()?;
    let account_id = match step.account_id {
        Some(account_id) => account_id,
        None => {
            // It starts empty: the bank's transactions arrive with the first sync.
            let input = AccountInput {
                name: step.name.clone(),
                kind: guess_kind(&step.name),
                on_budget: true,
                starting_balance: 0,
            };
            let id = backend.create_account(input).await?.id;
            *made = Some(id.clone());
            id
        }
    };
    let input = BankLinkInput {
        account_id: account_id.clone(),
        external_name: step.name,
        sync_start: step.sync_start,
    };
    ensure_current()?;
    backend
        .link_bank_account(connection_id, &step.external_id, input)
        .await?;
    Ok(account_id)
}
