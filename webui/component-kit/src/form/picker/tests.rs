use super::{PickOption, Row, listed};

fn options() -> Vec<PickOption> {
    vec![
        PickOption::new("", "No category", ""),
        PickOption::new("groceries", "Groceries", "Food"),
        PickOption::new("dining", "Dining out", "Food"),
        PickOption::new("fuel", "Fuel", "Car"),
        PickOption::new("repairs", "Car repairs", "Car"),
        PickOption::new("outdoors", "Outdoor gear", "Fun"),
    ]
}

/// The labels listed, headings in brackets.
fn shown(query: &str, recent: &[&str]) -> Vec<String> {
    let (options, recent) = (options(), recent.iter().map(|id| (*id).to_owned()));
    let rows = listed(&options, query, &recent.collect::<Vec<_>>());
    rows.into_iter()
        .map(|row| match row {
            Row::Heading(name) => format!("[{name}]"),
            Row::Option(index) => options[index].label.clone(),
        })
        .collect()
}

#[test]
fn picker_lists_the_ungrouped_choice_then_recent_ones_then_every_group_in_order() {
    let plain = shown("", &[]);
    let expected = [
        "No category",
        "[Food]",
        "Groceries",
        "Dining out",
        "[Car]",
        "Fuel",
        "Car repairs",
        "[Fun]",
        "Outdoor gear",
    ];
    assert_eq!(plain, expected);
    // Newest first; one that is gone, and the ungrouped choice, are not repeated as recent.
    let recent = shown("  ", &["fuel", "deleted", "", "groceries"]);
    assert_eq!(
        recent[..4],
        ["No category", "[Recent]", "Fuel", "Groceries"]
    );
    assert_eq!(recent[4..], expected[1..]);
}

#[test]
fn picker_filters_without_case_and_puts_the_best_match_first() {
    // A name that starts with it, then a later word that does, then any substring.
    assert_eq!(shown("OUT", &[]), ["Outdoor gear", "Dining out"]);
    assert_eq!(shown("ro", &[]), ["Groceries"]);
    // A name beats its group; the group's other members follow.
    assert_eq!(shown("car", &[]), ["Car repairs", "Fuel"]);
    assert_eq!(shown("food", &[]), ["Groceries", "Dining out"]);
    // Every word typed starts a word of the name.
    assert_eq!(shown("d o", &[]), ["Dining out"]);
    assert_eq!(shown("no", &[]), ["No category"]);
    assert_eq!(shown("zz", &[]), Vec::<String>::new());
    // Recent ones do not reorder a search.
    assert_eq!(shown("out", &["dining"]), ["Outdoor gear", "Dining out"]);
}
