//! What a change does, said before it is made. A declared row is one the server's
//! configuration lists. A change made here is kept: the configuration puts a value back only
//! when the configuration itself changes that value.

/// The one line behind the Declared mark.
pub const DECLARED: &str = "Declared in the server's configuration. What you change here is kept.";
/// Behind the "Edited here" mark of a declared row.
pub const EDITED_HERE: &str =
    "The declaration no longer changes this row unless its own value changes.";
pub const DECLARED_ORDER: &str = "The order you set is kept.";
pub(crate) const DECLARED_NAME: &str =
    "Declared: your name is kept until the configuration gives it another.";
pub(crate) const DECLARED_GROUP: &str =
    "Declared: it stays in the group you choose until the configuration moves it.";
pub(crate) const DECLARED_HIDDEN: &str =
    "Declared: hiding or showing it here is kept until the configuration says otherwise.";
pub(crate) const DECLARED_DELETE: &str = "Declared: it stays deleted and its declared amount is no longer budgeted. Its transactions stay where this delete puts them. The person who runs the server can bring it back.";
pub(crate) const DECLARED_GROUP_DELETE: &str = "Declared: the group and its declared categories stay deleted. The person who runs the server can bring them back.";

/// `1 transaction`, `12 transactions`.
pub fn counted(count: u32) -> String {
    if count == 1 {
        "1 transaction".to_owned()
    } else {
        format!("{count} transactions")
    }
}

/// What becomes of the transactions of something about to be deleted. `target` is the name
/// of the category chosen to take them; `count` is `None` until the usage has loaded.
pub(crate) fn fate(count: Option<u32>, target: Option<&str>) -> String {
    let Some(count) = count else {
        return match target {
            Some(target) => format!("Its transactions move to {target}."),
            None => "Its transactions are not counted yet.".to_owned(),
        };
    };
    let (verb, lose) = if count == 1 {
        ("moves", "loses its category")
    } else {
        ("move", "lose their category")
    };
    match (count, target) {
        (0, _) => "It has no transactions.".to_owned(),
        (_, Some(target)) => format!("{} {verb} to {target}.", counted(count)),
        (_, None) => format!("{} {lose}.", counted(count)),
    }
}

/// What the button that deletes says: a delete that hands transactions on is a merge.
pub(crate) fn delete_label(name: &str, count: Option<u32>, target: Option<&str>) -> String {
    match target {
        Some(target) if count != Some(0) => format!("Merge into {target}"),
        _ => format!("Delete {name}"),
    }
}

/// Said as soon as a typed name reads as the Uncategorized row, before the server refuses it.
pub(crate) const RESERVED_NAME: &str =
    "This name is reserved for transactions without a category. Choose another.";

/// Why `typed` cannot be saved over `current` (none for a new row), if it reads as the
/// Uncategorized row. A row keeps a reserved name an Actual client gave it.
pub(crate) fn reserved_problem(typed: &str, current: Option<&str>) -> Option<&'static str> {
    (!fgbudget_webui_model::is_free_name(typed.trim(), current)).then_some(RESERVED_NAME)
}
