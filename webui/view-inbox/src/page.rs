use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_inbox::{InboxCard, ProposalCard};
use fgbudget_webui_component_kit::{Chip, EmptyState, ListEnd, Toolbar, picks};
use fgbudget_webui_component_transactions::use_selection_here;
use fgbudget_webui_hook_resource::{Loaded, ResourceState, use_backend_resource};
use fgbudget_webui_model::{InboxBulkAction, category_choices};
use fgbudget_webui_provider_backend::use_api;

use crate::bar::InboxBar;
use crate::confirm::{Asked, ConfirmSheet};
use crate::controls::Controls;
use crate::feed::{Feed, Filter, Kind, Row, Sort};
use crate::proposal_bar::ProposalBar;
use crate::proposal_confirm::{DecideSheet, Deciding};
use crate::proposal_desk::{Desk, Marks};
use crate::proposal_words::merged;
use crate::sift::{STEP, empty_words, siblings, waiting_line};

#[component]
pub fn InboxPage(#[props(default)] show_proposals: bool) -> Element {
    let feed = use_backend_resource(|backend| async move { Feed::load(&*backend).await });
    rsx! {
        Loaded { resource: feed, rows: 6, ready: move |found: Feed| rsx! { Items { feed: found, show_proposals } } }
    }
}

#[component]
fn Items(feed: Feed, show_proposals: bool) -> Element {
    let api = use_api();
    let proposals_enabled = feed.proposals_enabled;
    let mut filter = use_signal(move || {
        if show_proposals && proposals_enabled {
            Filter::only(Kind::Proposals)
        } else {
            Filter::default()
        }
    });
    let mut sort = use_signal(Sort::default);
    let mut descending = use_signal(|| true);
    let mut size = use_signal(|| STEP);
    let selection = use_selection_here();
    let proposal_selection = use_selection_here();
    let mut asked = use_signal(|| None::<Asked>);
    let mut deciding = use_signal(|| None::<Deciding>);
    let marks = use_signal(Marks::default);
    let desk = Desk { api, marks };
    let kept = marks();
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let categories = match groups.state() {
        ResourceState::Ready(groups) => picks(category_choices(&groups, Some(false))),
        _ => Vec::new(),
    };
    let accounts = fgbudget_webui_hook_resource::use_account_directory().loaded();
    let combined = Feed {
        proposals: merged(&feed.proposals, &kept.failed),
        ..feed.clone()
    };
    let mut rows = combined.rows(filter(), sort(), descending());
    // Proposals behind the window count toward the line, though no step here reads them.
    let behind = feed.behind(filter());
    let total = rows.len();
    let limit = size();
    rows.truncate(limit);
    let loaded = rows.len();
    let has_more = loaded < total;
    let shown: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Item(item) => Some(item.clone()),
            _ => None,
        })
        .collect();
    let shown_proposals: Vec<_> = rows
        .iter()
        .filter_map(|row| match row {
            Row::Proposal(proposal) if proposal.is_pending() => Some(proposal.clone()),
            _ => None,
        })
        .collect();
    let sure: Vec<_> = shown
        .iter()
        .filter(|item| {
            item.sure_suggestion().is_some()
                && !item.transaction.is_credit_payment_suggestion(&accounts)
        })
        .cloned()
        .collect();
    let sure_count = sure.len();
    let is_picking = selection.is_picking() || proposal_selection.is_picking();
    let has_items = !shown.is_empty();
    let has_proposals = !shown_proposals.is_empty();
    let reset = use_callback(move |()| {
        size.set(STEP);
        selection.set_picking(false);
        proposal_selection.set_picking(false);
    });
    let is_empty = feed.inbox.items.is_empty() && feed.proposals.is_empty();
    rsx! {
        div { class: "page inbox-page",
            Toolbar {
                label: "Inbox filters and sorting",
                actions: rsx! {
                    if sure_count > 0 && api.is_writer() {
                        button {
                            class: "btn", id: "accept-changes", r#type: "button",
                            title: "{sure_count} with a confident suggestion",
                            "aria-label": "Accept changes: {sure_count} with a confident suggestion",
                            onclick: move |_| asked.set(Some(Asked { items: sure.clone(), action: InboxBulkAction::Accept { always: false } })),
                            "Accept changes " span { class: "n", "{sure_count}" }
                        }
                    }
                    if api.is_writer() && !rows.is_empty() {
                        Chip { is_on: is_picking, onclick: move |_| {
                            selection.set_picking(!is_picking && has_items);
                            proposal_selection.set_picking(!is_picking && has_proposals);
                        }, "Select" }
                    }
                },
                Controls {
                    feed: feed.clone(), filter: filter(), sort: sort(), descending: descending(),
                    onfilter: move |next| { reset.call(()); filter.set(next); },
                    onsort: move |next| { reset.call(()); sort.set(next); },
                    onreverse: move |()| { reset.call(()); descending.toggle(); },
                }
            }
            div { class: "inbox-bulk",
                if !shown.is_empty() {
                    InboxBar { selection, shown: shown.clone(), categories: categories.clone(), onask: move |ask| asked.set(Some(ask)) }
                }
                if !shown_proposals.is_empty() {
                    ProposalBar { selection: proposal_selection, shown: shown_proposals, onask: move |ask| deciding.set(Some(ask)) }
                }
            }
            if rows.is_empty() {
                if is_empty {
                    EmptyState {
                        icon: if feed.inbox.enabled { Icon::Check } else { Icon::Inbox },
                        title: empty_words(feed.inbox.enabled).0,
                        text: empty_words(feed.inbox.enabled).1.to_owned(),
                    }
                } else {
                    EmptyState { icon: Icon::Inbox, title: "No matching items", text: "Choose another type or select All." }
                }
            }
            div { class: "cards",
                for row in rows {
                    match row {
                        Row::Item(item) => rsx! {
                            InboxCard { key: "item-{item.id}", siblings: siblings(&feed.inbox.items, &item), item, categories: categories.clone(), selection }
                        },
                        Row::Proposal(proposal) => {
                            let shown = proposal.revised_at;
                            rsx! {
                                ProposalCard {
                                    key: "proposal-{proposal.id}",
                                    has_moved: kept.moved.contains(&proposal.id),
                                    is_busy: kept.busy.contains(&proposal.id),
                                    proposal, selection: proposal_selection,
                                    onapprove: move |id| desk.approve(id, shown),
                                    onreject: move |id| desk.reject(id),
                                    ondismiss: move |id: String| desk.dismiss(&id),
                                }
                            }
                        }
                    }
                }
            }
            if has_more || behind > 0 || limit > STEP {
                div { class: "count",
                    span { id: "inbox-count", role: "status", "{waiting_line(loaded, (total + behind) as u32, has_more || behind > 0)}" }
                    if has_more {
                        ListEnd { count: "inbox-count", shown: loaded, onmore: move |()| size.set(limit + STEP) }
                    }
                }
            }
            if let Some(ask) = asked() {
                ConfirmSheet { asked: ask, categories: categories.clone(), selection, onclose: move |()| asked.set(None) }
            }
            if let Some(ask) = deciding() {
                DecideSheet { deciding: ask, selection: proposal_selection, desk, onclose: move |()| deciding.set(None) }
            }
        }
    }
}
