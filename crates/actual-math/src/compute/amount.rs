/// The largest magnitude the client's arithmetic accepts (`safeNumber`): 2^51 - 1 minor units.
pub const MAX_AMOUNT: i64 = (1 << 51) - 1;

/// A result the client would accept, or `None` where it throws.
pub(crate) fn checked(value: i128) -> Option<i64> {
    i64::try_from(value)
        .ok()
        .filter(|v| (-MAX_AMOUNT..=MAX_AMOUNT).contains(v))
}

/// Sums in 128 bits, so only the result is judged, as the client judges only its result.
pub(crate) fn total(values: impl IntoIterator<Item = i64>) -> Option<i64> {
    checked(values.into_iter().map(i128::from).sum())
}
