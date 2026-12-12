use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_model::{Backend, BackendError, Listing, Page, PageRequest, read_listing};
use fgbudget_webui_provider_backend::use_api;

use crate::{BackendResource, ResourceState, use_backend_resource};

/// How many rows the first read asks for, and how many each step at the list's end adds.
pub const PAGE_STEP: u32 = 50;

/// A list read by cursor that grows a page at a time. Copy, like the signals it holds.
pub struct PagedList<K: 'static, T: 'static> {
    first: BackendResource<(K, Vec<T>)>,
    added: Signal<Vec<T>>,
    next: Signal<Option<String>>,
    depth: Signal<u32>,
    is_reading: Signal<bool>,
    more: Callback<()>,
}

impl<K, T> Clone for PagedList<K, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K, T> Copy for PagedList<K, T> {}

impl<K: Clone, T: Clone> PagedList<K, T> {
    /// The query the rows answer and every row read so far: the first read and each step.
    pub fn state(&self) -> ResourceState<(K, Listing<T>)> {
        match self.first.state() {
            ResourceState::Loading => ResourceState::Loading,
            ResourceState::Failed(error) => ResourceState::Failed(error),
            ResourceState::Ready((query, mut items)) => {
                items.extend(self.added.read().iter().cloned());
                let next = self.next.read().clone();
                let has_more = next.is_some();
                let listing = Listing {
                    items,
                    has_more,
                    next,
                };
                ResourceState::Ready((query, listing))
            }
        }
    }

    /// Why the newest reload failed while the rows before it are still shown.
    pub fn reload_error(&self) -> Option<Rc<BackendError>> {
        self.first.reload_error()
    }

    /// Whether a step is on its way.
    pub fn is_reading(&self) -> bool {
        *self.is_reading.read()
    }

    /// Whether a step was added under the first read, so the count line stays after the last.
    pub fn is_paged(&self) -> bool {
        *self.depth.read() > PAGE_STEP
    }

    /// Reads again from the top, as deep as the list is now.
    pub fn restart(&mut self) {
        self.first.restart();
    }

    /// Adds the page behind the last row. Nothing while one is on its way or at the end.
    pub fn more(&self) {
        self.more.call(());
    }
}

fn pass(mut turn: Signal<u64>) {
    let next = *turn.peek() + 1;
    turn.set(next);
}

/// Reads the list `read` pages through for the query `query` returns: `PAGE_STEP` rows, then
/// one page behind the cursor at each `more`. A reload after a write, or `restart`, reads as
/// deep as the list is in requests of at most a server's page; a new query starts again.
pub fn use_paged_list<K, T, Q, R, Fut>(mut query: Q, read: R) -> PagedList<K, T>
where
    K: Clone + PartialEq + 'static,
    T: Clone + 'static,
    Q: FnMut() -> K + 'static,
    R: Fn(Rc<dyn Backend>, K, PageRequest) -> Fut + 'static,
    Fut: Future<Output = Result<Page<T>, BackendError>> + 'static,
{
    let api = use_api();
    let read = Rc::new(read);
    let mut added = use_signal(Vec::<T>::new);
    let mut next = use_signal(|| None::<String>);
    // The query the rows on screen answer, and how deep a reload of it reads.
    let mut shown = use_signal(|| None::<K>);
    let mut depth = use_signal(|| PAGE_STEP);
    let mut is_reading = use_signal(|| false);
    // Counts the first reads, so a step asked for before one of them is not added after it.
    let turn = use_signal(|| 0_u64);
    let reader = read.clone();
    let first = use_backend_resource(move |backend| {
        let asked = query();
        let is_same = shown.peek().as_ref() == Some(&asked);
        let wanted = if is_same { *depth.peek() } else { PAGE_STEP };
        pass(turn);
        let read = reader.clone();
        async move {
            let listing =
                read_listing(wanted, |page| read(backend.clone(), asked.clone(), page)).await?;
            pass(turn);
            added.set(Vec::new());
            next.set(listing.next);
            depth.set(wanted);
            shown.set(Some(asked.clone()));
            Ok((asked, listing.items))
        }
    });
    let more = use_callback(move |()| {
        let (Some(after), Some(asked)) = (next.peek().clone(), shown.peek().clone()) else {
            return;
        };
        if *is_reading.peek() {
            return;
        }
        is_reading.set(true);
        let (backend, asked_in, read) = (api.backend(), *turn.peek(), read.clone());
        spawn(async move {
            let request = PageRequest {
                size: Some(PAGE_STEP),
                after: Some(after),
            };
            let answer = read(backend, asked, request).await;
            is_reading.set(false);
            if *turn.peek() != asked_in {
                return;
            }
            match answer {
                Ok(page) => {
                    // An empty page with a cursor would never end; it is taken as the last.
                    let is_empty = page.items.is_empty();
                    let count = u32::try_from(page.items.len()).unwrap_or(u32::MAX);
                    let deeper = depth.peek().saturating_add(count);
                    depth.set(deeper);
                    added.write().extend(page.items);
                    next.set(page.next.filter(|_| !is_empty));
                }
                Err(error) => api.handle_error(&error),
            }
        });
    });
    PagedList {
        first,
        added,
        next,
        depth,
        is_reading,
        more,
    }
}
