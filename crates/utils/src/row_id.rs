/// How long the id of a budget row may be, in characters.
pub const MAX_ROW_ID_CHARS: usize = 128;

/// Whether text may be the id of a row of a budget, as its clients write them: UUIDs, the
/// default budget's fixed ids, anything short and printable. The length is in characters,
/// the one count every layer that sees an id agrees on.
pub fn is_row_id(id: &str) -> bool {
    !id.is_empty() && !id.chars().any(char::is_control) && id.chars().count() <= MAX_ROW_ID_CHARS
}

#[cfg(test)]
mod tests {
    use super::{MAX_ROW_ID_CHARS, is_row_id};

    #[test]
    fn row_id_length_is_counted_in_characters_not_bytes() {
        // Two bytes each: 128 characters in 256 bytes.
        let wide = "é".repeat(MAX_ROW_ID_CHARS);
        assert_eq!(wide.len(), 2 * MAX_ROW_ID_CHARS);
        assert!(is_row_id(&wide));
        assert!(!is_row_id(&"é".repeat(MAX_ROW_ID_CHARS + 1)));
        assert!(is_row_id(&"a".repeat(MAX_ROW_ID_CHARS)));
        assert!(!is_row_id(&"a".repeat(MAX_ROW_ID_CHARS + 1)));
    }

    #[test]
    fn row_id_is_not_empty_and_holds_no_control_character() {
        assert!(is_row_id("4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e10"));
        assert!(is_row_id("бюджет 預算"));
        assert!(!is_row_id(""));
        assert!(!is_row_id("a\nb"));
        assert!(!is_row_id("a\u{0}"));
    }
}
