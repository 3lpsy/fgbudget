use crate::{BackendError, Page, PageRequest};

/// The newest part of a list that pages: as many items as were asked for, and whether the
/// server holds more behind them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listing<T> {
    pub items: Vec<T>,
    pub has_more: bool,
    /// What reads on from the last item, as `PageRequest::after`: `None` at the list's end,
    /// and for a list that is not read by cursor.
    pub next: Option<String>,
}

impl<T: Clone> Listing<T> {
    /// The first `limit` of `all`, with no cursor behind them.
    pub fn first(all: &[T], limit: u32) -> Self {
        let limit = usize::try_from(limit.max(1)).unwrap_or(usize::MAX);
        Self {
            items: all.iter().take(limit).cloned().collect(),
            has_more: all.len() > limit,
            next: None,
        }
    }
}

/// The most a server lets one page hold.
const MAX_PAGE_SIZE: u32 = 500;

/// The first `limit` items of a list that pages, read through `page` one request at a time
/// until enough have landed or the list ends, and the cursor it stopped at.
pub async fn read_listing<T, F, Fut>(limit: u32, mut page: F) -> Result<Listing<T>, BackendError>
where
    F: FnMut(PageRequest) -> Fut,
    Fut: Future<Output = Result<Page<T>, BackendError>>,
{
    let wanted = usize::try_from(limit.max(1)).unwrap_or(usize::MAX);
    let mut items: Vec<T> = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let left = u32::try_from(wanted - items.len()).unwrap_or(MAX_PAGE_SIZE);
        let request = PageRequest {
            size: Some(left.min(MAX_PAGE_SIZE)),
            after,
        };
        let answer = page(request).await?;
        let is_empty = answer.items.is_empty();
        items.extend(answer.items);
        // An empty page with a cursor would never end; treat it as the last.
        after = answer.next.filter(|_| !is_empty);
        if after.is_none() || items.len() >= wanted {
            let has_more = after.is_some();
            return Ok(Listing {
                items,
                has_more,
                next: after,
            });
        }
    }
}
