use std::rc::Rc;

use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon};

use crate::feed::{Feed, Filter, Kind, Sort};

#[component]
pub(crate) fn Controls(
    feed: Feed,
    filter: Filter,
    sort: Sort,
    descending: bool,
    onfilter: EventHandler<Filter>,
    onsort: EventHandler<Sort>,
    onreverse: EventHandler<()>,
) -> Element {
    let mut is_open = use_signal(|| false);
    let mut trigger = use_signal(|| None::<Rc<MountedData>>);
    let close = use_callback(move |()| {
        is_open.set(false);
        if let Some(field) = trigger() {
            spawn(async move {
                let _ = field.set_focus(true).await;
            });
        }
    });
    let enabled = feed.proposals_enabled;
    let all = filter.is_all(enabled);
    let direction = if descending {
        "Descending"
    } else {
        "Ascending"
    };
    let total = feed.inbox.counts.total as usize + feed.pending;
    rsx! {
        div { class: "inbox-controls",
            onkeydown: move |event| { if event.key() == Key::Escape { close.call(()); } },
            div { class: "inbox-types",
                button {
                    id: "inbox-types",
                    onmounted: move |event| trigger.set(Some(event.data())),
                    class: "inbox-control inbox-type-button",
                    r#type: "button",
                    "aria-label": "Types: {filter.label(enabled)}",
                    "aria-expanded": "{is_open()}",
                    "aria-controls": "inbox-type-options",
                    onclick: move |_| is_open.toggle(),
                    span { class: "trunc", "{filter.label(enabled)}" }
                    Glyph { icon: Icon::Down }
                }
                if is_open() {
                    div { class: "inbox-filter-dismiss", onclick: move |_| close.call(()) }
                    div {
                        class: "inbox-type-options",
                        id: "inbox-type-options",
                        role: "group",
                        "aria-label": "Inbox types",
                        label { class: "inbox-type-all",
                            input {
                                r#type: "checkbox", checked: all,
                                onmounted: move |element| async move { let _ = element.set_focus(true).await; },
                                onchange: move |_| onfilter.call(if all { Filter::none() } else { Filter::default() }),
                            }
                            span { "All" }
                            span { class: "n", "{total}" }
                        }
                        for kind in Kind::ALL.into_iter().filter(|kind| *kind != Kind::Proposals || enabled) {
                            label {
                                key: "{kind.label()}",
                                "data-kind": kind.label(),
                                input {
                                    r#type: "checkbox", checked: filter.is_selected(kind),
                                    onchange: move |_| {
                                        let mut next = filter;
                                        next.toggle(kind);
                                        onfilter.call(next);
                                    },
                                }
                                span { "{kind.label()}" }
                                span { class: "n", "{feed.count(kind)}" }
                            }
                        }
                    }
                }
            }
            label { class: "inbox-control inbox-sort",
                span { class: "dim", "Sort by" }
                select {
                    id: "inbox-sort", "aria-label": "Sort by", value: sort.label(),
                    onchange: move |event| onsort.call(Sort::parse(&event.value())),
                    for choice in Sort::ALL {
                        option { value: choice.label(), "{choice.label()}" }
                    }
                }
                Glyph { icon: Icon::Down }
            }
            button {
                id: "inbox-sort-order",
                class: "inbox-control inbox-sort-order",
                r#type: "button",
                "aria-label": "Sort order: {direction}. Toggle sort order",
                title: "{direction}. Toggle sort order",
                onclick: move |_| onreverse.call(()),
                svg { class: "ic", view_box: "0 0 24 24", "aria-hidden": "true",
                    path { d: if descending { "M7 4v16m-4-4 4 4 4-4M14 5h7M14 10h5M14 15h3" } else { "M7 20V4m-4 4 4-4 4 4M14 5h3M14 10h5M14 15h7" } }
                }
            }
        }
    }
}
