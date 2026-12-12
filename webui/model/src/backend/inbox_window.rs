use super::{Backend, Outcome};
use crate::{Inbox, InboxItem, PageRequest};

/// The inbox as its page shows it: the newest waiting items and how many wait in all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxWindow {
    /// `items` are the first read; `counts` are of every waiting item.
    pub inbox: Inbox,
    /// Whether the list goes on behind the last item.
    pub has_more: bool,
}

/// Reads the first `wanted` waiting items a page at a time, with the counts of all of them.
/// The server chooses the page size, and a page may come short and still name a next one.
pub async fn inbox_window(backend: &dyn Backend, wanted: usize) -> Outcome<InboxWindow> {
    let counts = backend.inbox_counts().await?;
    let mut items: Vec<InboxItem> = Vec::new();
    let mut after = None;
    let has_more = loop {
        let asked = PageRequest { size: None, after };
        let page = backend.inbox_page(None, asked).await?;
        items.extend(page.items);
        after = page.next;
        if after.is_none() || items.len() >= wanted {
            break after.is_some() || items.len() > wanted;
        }
    };
    items.truncate(wanted);
    // Only an empty inbox needs to say whether anything fills it.
    let enabled = !items.is_empty() || {
        let features = backend.about().await?.features;
        features.worker || features.bank_sync
    };
    let inbox = Inbox {
        enabled,
        counts,
        items,
    };
    Ok(InboxWindow { inbox, has_more })
}
