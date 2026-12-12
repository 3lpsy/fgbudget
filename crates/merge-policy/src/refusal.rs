/// Why two rows are not merged or linked as a transfer, or a merge is not split apart. Messages name the rule, never
/// budget data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("a transaction cannot be merged with itself")]
    SameRow,
    #[error("a part of a split is merged through its split")]
    Part,
    #[error("a starting balance is not merged")]
    StartingBalance,
    #[error("a reconciled transaction is locked; unlock it in an Actual client first")]
    Reconciled,
    #[error("the two are in different accounts and are not the two sides of one transfer")]
    DifferentAccounts,
    #[error("the two are transfers with different accounts")]
    DifferentTransfers,
    #[error("money in and money out are not one transaction")]
    OppositeSigns,
    #[error("the split's parts do not add up to the merged amount; change the split first")]
    SplitAmount,
    #[error("a split with a transfer among its parts, or a split and a transfer, are not merged")]
    SplitTransfer,
    #[error("amount out of range")]
    Amount,
    #[error("a split or a part of one is not linked as a transfer")]
    LinkSplit,
    #[error("a starting balance is not linked as a transfer")]
    LinkStartingBalance,
    #[error("one of the two is already a transfer")]
    LinkTransfer,
    #[error("the two sides of a transfer lie in two different accounts")]
    LinkSameAccount,
    #[error("a transfer is money out of one account and into the other")]
    LinkSameSigns,
    #[error("the two amounts are too far apart to be one transfer")]
    LinkAmount,
    #[error("the two dates are too far apart to be one transfer")]
    LinkDate,
}

impl Refusal {
    /// Whether the budget's state forbids it (409 for a client) and not the request itself.
    pub fn is_conflict(self) -> bool {
        matches!(self, Self::Reconciled | Self::SplitAmount)
    }
}
