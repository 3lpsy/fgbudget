use fgbudget_webui_model::{InboxItem, InboxKind};

/// The other items that wait for a category for the same payee: "Accept always" files them too.
pub(crate) fn siblings(items: &[InboxItem], of: &InboxItem) -> Vec<InboxItem> {
    let Some(payee) = of.transaction.payee_id.as_ref() else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|item| item.id != of.id && matches!(item.kind, InboxKind::Categorize { .. }))
        .filter(|item| item.transaction.payee_id.as_ref() == Some(payee))
        .cloned()
        .collect()
}

/// What an empty inbox says: what fills it, or that nothing on this server does.
pub(crate) fn empty_words(is_filled: bool) -> (&'static str, &'static str) {
    if is_filled {
        (
            "All caught up",
            "Uncategorized bank transactions, forwarded receipts and possible duplicates land here.",
        )
    } else {
        (
            "The inbox is off",
            "It fills from bank sync and forwarded receipts. The server's configuration turns them on.",
        )
    }
}

/// How many items one more look at the end of the list adds.
pub(crate) const STEP: usize = 50;

/// `50 of 80` while the list goes on, `All 80 shown` once its last step landed. The count can
/// trail the list by an item answered elsewhere, so it never reads as less than what is shown.
pub(crate) fn waiting_line(shown: usize, total: u32, has_more: bool) -> String {
    if !has_more {
        return format!("All {shown} shown");
    }
    let total = usize::try_from(total).unwrap_or(usize::MAX).max(shown);
    format!("{shown} of {total}")
}
