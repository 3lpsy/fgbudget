use super::{ensure_free_name, ensure_id};

#[test]
fn a_change_id_of_128_multi_byte_characters_is_valid_as_the_wire_says() {
    assert!(ensure_id(&"預".repeat(128)).is_ok());
    assert!(ensure_id(&"預".repeat(129)).is_err());
    assert!(ensure_id("").is_err());
    assert!(ensure_id("a\tb").is_err());
}

#[test]
fn a_pseudo_category_name_is_refused_unless_the_row_already_has_it() {
    assert!(ensure_free_name(" uncategorised ", None).is_err());
    assert!(ensure_free_name("Uncategorized", Some("General")).is_err());
    assert!(ensure_free_name("Uncategorized", Some("Uncategorized")).is_ok());
    assert!(ensure_free_name("Uncategorized fees", None).is_ok());
}
