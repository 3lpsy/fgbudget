use fgbudget_wire::AccountKind;

/// The kind of an account nobody told fgbudget the kind of: one an Actual client made. Actual
/// only knows on and off budget, so that is all there is to go by.
pub(crate) fn default_kind(on_budget: bool) -> AccountKind {
    if on_budget {
        AccountKind::Checking
    } else {
        AccountKind::Investment
    }
}

/// A count as the wire carries it.
pub fn count(value: i64) -> u32 {
    u32::try_from(value.max(0)).unwrap_or(u32::MAX)
}
