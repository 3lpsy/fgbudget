use crate::MerkleError;

const MINUTE_MS: u64 = 60_000;
// Upstream pads a partial key to the length of a present-day key before reading it as a time.
const FULL_KEY_LEN: usize = 16;

/// The path of a time in the trie: its minute count in base 3, most significant digit first,
/// not padded. Minute 0 is the single digit 0.
pub(crate) fn key_digits(millis: u64) -> Vec<u8> {
    let mut minutes = millis / MINUTE_MS;
    let mut digits = vec![(minutes % 3) as u8];
    minutes /= 3;
    while minutes > 0 {
        digits.push((minutes % 3) as u8);
        minutes /= 3;
    }
    digits.reverse();
    digits
}

/// The earliest time under a key prefix, in milliseconds. A key longer than 16 digits is read
/// as it is; upstream throws there, which first matters in 2051.
pub(crate) fn key_to_millis(digits: &[u8]) -> Result<u64, MerkleError> {
    let padding = FULL_KEY_LEN.saturating_sub(digits.len());
    digits
        .iter()
        .copied()
        .chain(std::iter::repeat_n(0, padding))
        .try_fold(0u64, |minutes, digit| {
            minutes.checked_mul(3)?.checked_add(u64::from(digit))
        })
        .and_then(|minutes| minutes.checked_mul(MINUTE_MS))
        .ok_or(MerkleError::KeyRange)
}
