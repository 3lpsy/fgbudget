//! A list read by cursor up to a limit, as every list page that grows reads it.
use fgbudget_webui_model::{BackendError, Page, PageRequest, read_listing};
use std::task::{Context, Poll, Waker};

/// Nothing here waits, so one poll finishes it.
fn now<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
    }
}

/// A server holding the numbers below `total`, its cursor the next number to send.
fn numbers(
    total: u32,
) -> impl Fn(PageRequest) -> std::future::Ready<Result<Page<u32>, BackendError>> {
    move |request: PageRequest| {
        let start: u32 = request
            .after
            .as_deref()
            .map_or(0, |after| after.parse().unwrap());
        let end = (start + request.size.unwrap()).min(total);
        let next = (end < total).then(|| end.to_string());
        std::future::ready(Ok(Page {
            items: (start..end).collect(),
            next,
        }))
    }
}

#[test]
fn listing_a_list_is_read_page_by_page_up_to_its_limit() {
    let first = now(read_listing(50, numbers(120))).unwrap();
    assert_eq!((first.items.len(), first.has_more), (50, true));
    // The cursor it stopped at reads on from there.
    assert_eq!(first.next.as_deref(), Some("50"));
    let all = now(read_listing(150, numbers(120))).unwrap();
    assert_eq!(
        (all.items.len(), all.has_more, all.next),
        (120, false, None)
    );
    // Above the most one page holds, it takes more than one request.
    let deep = now(read_listing(1200, numbers(1000))).unwrap();
    assert_eq!(deep.items, (0..1000).collect::<Vec<_>>());
}

#[test]
fn listing_an_empty_page_with_a_cursor_ends_the_list() {
    let endless = |_request: PageRequest| {
        std::future::ready(Ok::<_, BackendError>(Page::<u32> {
            items: Vec::new(),
            next: Some("again".to_owned()),
        }))
    };
    let listing = now(read_listing(50, endless)).unwrap();
    assert_eq!((listing.items.len(), listing.has_more), (0, false));
    assert_eq!(listing.next, None);
}
