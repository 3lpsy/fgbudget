use super::{PseudoCategory, is_free_name, is_reserved_name};

#[test]
fn reserved_names_fold_case_and_surrounding_whitespace() {
    for name in [
        "Uncategorized",
        "uncategorized",
        "UNCATEGORIZED",
        "  Uncategorized\t",
        "\u{a0}uncategorised\u{2003}",
    ] {
        assert!(is_reserved_name(name), "{name:?}");
        assert_eq!(
            PseudoCategory::named(name),
            Some(PseudoCategory::Uncategorized)
        );
    }
}

#[test]
fn names_that_only_resemble_it_are_free() {
    for name in [
        "",
        "Uncategorized fees",
        "Un categorized",
        "Not uncategorized",
        "General",
    ] {
        assert!(!is_reserved_name(name), "{name:?}");
    }
}

#[test]
fn the_id_is_stable_and_is_no_uuid() {
    let pseudo = PseudoCategory::Uncategorized;
    assert_eq!(pseudo.id(), "fgbudget:uncategorized");
    assert_eq!(pseudo.name(), "Uncategorized");
    assert_eq!(PseudoCategory::from_id(pseudo.id()), Some(pseudo));
    assert_eq!(PseudoCategory::from_id("uncategorized"), None);
    // Its own name is reserved, so no stored row can be shown under it.
    assert!(is_reserved_name(pseudo.name()));
}

#[test]
fn a_row_keeps_the_reserved_name_it_has_and_takes_no_other() {
    assert!(is_free_name("Uncategorized", Some("Uncategorized")));
    assert!(is_free_name("General", Some("Uncategorized")));
    assert!(is_free_name("Uncategorized fees", None));
    assert!(!is_free_name("Uncategorized", None));
    assert!(!is_free_name("uncategorized", Some("Uncategorized")));
    assert!(!is_free_name("Uncategorised", Some("General")));
}
