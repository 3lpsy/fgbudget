/// What the page offers of the open budget's banks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BankAccess {
    /// Connect, manage, reconnect, link and disconnect.
    Manage,
    /// A writer the budget was shared with: the states, "Sync now" and one line of why no more.
    OwnerOnly,
    /// A sign-in that may only read: the states alone.
    ReadOnly,
}

/// What a writer who may not manage the banks reads where the controls would be: who can,
/// by name when the budget's people are known, and what is still theirs to do.
pub(crate) fn owner_only_words(owner: Option<&str>, can_sync: bool) -> String {
    let who = match owner {
        Some(name) => format!("{name}, the budget's owner, manages"),
        None => "The budget's owner manages".to_owned(),
    };
    let still = if can_sync { " You can still sync." } else { "" };
    format!("{who} the bank connections.{still}")
}

/// The server refuses a bank change to anyone but the owner or an admin, so the page offers
/// none to the others instead of letting a press find out.
pub(crate) fn bank_access(can_write: bool, can_manage: bool) -> BankAccess {
    match (can_write, can_manage) {
        (false, _) => BankAccess::ReadOnly,
        (true, true) => BankAccess::Manage,
        (true, false) => BankAccess::OwnerOnly,
    }
}
