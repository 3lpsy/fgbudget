use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, EmptyState, ErrorState, ListEnd, Options, Select, Skeleton, Stale,
    TextInput, Toolbar,
};
use fgbudget_webui_hook_resource::{ResourceState, use_paged_list, use_search};
use fgbudget_webui_model::{ReferenceQuery, ReferenceState, ReferenceSummary};
use fgbudget_webui_provider_backend::use_api;

use crate::add::AddSheet;
use crate::rows::DocumentRow;
use crate::words::count_line;

/// The filter's choices with their counts; an empty value is every document.
fn state_options(summary: &ReferenceSummary) -> Options {
    let every = std::iter::once((String::new(), format!("All ({})", summary.total())));
    let each = ReferenceState::ALL.into_iter().map(|state| {
        let label = format!("{} ({})", state.label(), summary.count(state));
        (state.as_str().to_owned(), label)
    });
    every.chain(each).collect()
}

fn state_of(value: &str) -> Option<ReferenceState> {
    ReferenceState::ALL
        .into_iter()
        .find(|state| state.as_str() == value)
}

/// Every document, a step at a time: the filter and the search are answered by the server,
/// and Add takes a pasted text or a text file.
#[component]
pub(crate) fn DocumentList(summary: ReferenceSummary) -> Element {
    let api = use_api();
    let can_write = api.is_writer();
    let search = use_search();
    let mut state = use_signal(|| None::<ReferenceState>);
    let mut is_adding = use_signal(|| false);
    let mut documents = use_paged_list(
        move || ReferenceQuery {
            state: state(),
            search: search.search.cloned(),
        },
        |backend, query, page| async move { backend.reference_page(query, page).await },
    );
    let toolbar = rsx! {
        Toolbar {
            label: "State",
            search: rsx! {
                TextInput {
                    id: "reference-search",
                    kind: "search",
                    value: search.typed.cloned(),
                    placeholder: "Search",
                    icon: Icon::Search,
                    label: "Search reference documents",
                    oninput: search.oninput,
                }
            },
            actions: rsx! {
                if can_write {
                    Button { kind: ButtonKind::Quiet, icon: Icon::Plus, id: "reference-add", onclick: move |_| is_adding.set(true), "Add" }
                }
            },
            span { class: if state().is_none() { "chip" } else { "chip on" },
                Select {
                    id: "reference-filter",
                    label: "State",
                    options: state_options(&summary),
                    value: state().map(ReferenceState::as_str).unwrap_or_default(),
                    is_bare: true,
                    onchange: move |value: String| state.set(state_of(&value)),
                }
            }
        }
    };
    let sheet = rsx! {
        if is_adding() {
            AddSheet { max_chars: summary.max_document_chars, max_pdf_bytes: summary.max_pdf_bytes, onclose: move |()| is_adding.set(false) }
        }
    };
    let stale = documents.reload_error();
    let (asked, listing) = match documents.state() {
        ResourceState::Loading => {
            return rsx! {
                {toolbar}
                Skeleton { rows: 6 }
                {sheet}
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                {toolbar}
                ErrorState { message: error.to_string(), onretry: move |()| documents.restart() }
                {sheet}
            };
        }
        ResourceState::Ready(ready) => ready,
    };
    let shown = listing.items.len();
    let is_narrowed = !asked.search.is_empty() || asked.state.is_some();
    rsx! {
        if let Some(error) = stale {
            Stale { message: error.to_string() }
        }
        {toolbar}
        if shown == 0 && !is_narrowed {
            EmptyState { icon: Icon::Book, title: "No documents yet", text: "Add an order list or notes that say how things are categorized." }
        } else if shown == 0 {
            EmptyState { icon: Icon::Search, title: "Nothing matches",
                Button {
                    kind: ButtonKind::Quiet,
                    onclick: move |_| {
                        search.clear();
                        state.set(None);
                    },
                    "Show all"
                }
            }
        } else {
            div { id: "reference-list",
                for document in listing.items.clone() {
                    DocumentRow { key: "{document.id}", document }
                }
            }
            div { class: "count",
                span { id: "reference-count", role: "status", "{count_line(shown, listing.has_more)}" }
                if listing.has_more {
                    ListEnd {
                        count: "reference-count",
                        shown,
                        is_busy: documents.is_reading(),
                        onmore: move |()| documents.more(),
                    }
                }
            }
        }
        {sheet}
    }
}
