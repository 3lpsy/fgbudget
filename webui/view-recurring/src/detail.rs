use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    EmptyState, ErrorState, Section, Skeleton, Stale, picks, picks_after,
};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Date, RecurringPriceChange, category_choices};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::use_api;
use fgbudget_webui_sitemap::path;

use crate::charges::Charges;
use crate::edit::EditSheet;
use crate::head::Head;
use crate::menu::DeleteSheet;
use crate::page::Off;
use crate::words::day_words;

/// The sheet open over the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Edit,
    Delete,
}

/// Each move of the price, newest first.
#[component]
fn PriceChanges(changes: Vec<RecurringPriceChange>, today: Date) -> Element {
    rsx! {
        Section { title: "Price changes",
            for change in changes.into_iter().rev() {
                div { key: "{change.date}-{change.to}", class: "rw one rpc",
                    span { class: "p", "{day_words(change.date, today)}" }
                    span { class: "r n", "{amount(change.from)} to {amount(change.to)}" }
                }
            }
        }
    }
}

/// `/recurring/:id`: one item's figures, its price changes and the charges linked to it.
#[component]
pub fn RecurringItemPage(id: String) -> Element {
    let api = use_api();
    let nav = use_navigator();
    let today = api.clock().today;
    let asked = id.clone();
    let mut detail = use_backend_resource(move |backend| {
        let id = asked.clone();
        async move { backend.recurring_item(&id).await }
    });
    let groups = use_backend_resource(|backend| async move { backend.category_groups().await });
    let mut open = use_signal(|| None::<Open>);
    let close = use_callback(move |()| open.set(None));
    let leave = use_callback(move |()| {
        open.set(None);
        let _ = nav.replace(path::RECURRING);
    });
    let stale = detail.reload_error();
    let found = match detail.state() {
        ResourceState::Loading => {
            return rsx! {
                div { class: "page recp",
                    Skeleton { rows: 8 }
                }
            };
        }
        ResourceState::Failed(error) if error.is_feature_disabled() => {
            return rsx! {
                div { class: "page recp",
                    Off {}
                }
            };
        }
        ResourceState::Failed(error) if error.is_not_found() => {
            return rsx! {
                div { class: "page recp",
                    EmptyState { icon: Icon::Search, title: "No such item", text: "It may have been deleted, here or in an Actual client.",
                        Link { class: "btn", to: path::RECURRING, "All recurring" }
                    }
                }
            };
        }
        ResourceState::Failed(error) => {
            return rsx! {
                div { class: "page recp",
                    ErrorState { message: error.to_string(), onretry: move |()| detail.restart() }
                }
            };
        }
        ResourceState::Ready(found) => found,
    };
    let loaded = match groups.state() {
        ResourceState::Ready(loaded) => loaded,
        _ => Vec::new(),
    };
    // Hidden categories too: a charge may sit in one.
    let names: Vec<(String, String)> = loaded
        .iter()
        .flat_map(|group| group.categories.iter())
        .map(|category| (category.id.clone(), category.name.clone()))
        .collect();
    let categories = picks_after("", "No category", &picks(category_choices(&loaded, None)));
    let item = found.item;
    rsx! {
        div { class: "page recp",
            p { class: "catk",
                Link { class: "link", to: path::RECURRING, "All recurring" }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            Head {
                item: item.clone(),
                today,
                onedit: move |()| open.set(Some(Open::Edit)),
                ondelete: move |()| open.set(Some(Open::Delete)),
            }
            if !found.price_changes.is_empty() {
                PriceChanges { changes: found.price_changes.clone(), today }
            }
            Charges { item_id: item.id.clone(), names, today }
            if open() == Some(Open::Edit) {
                EditSheet { item: item.clone(), categories, onclose: close }
            }
            if open() == Some(Open::Delete) {
                DeleteSheet { item: item.clone(), onclose: close, ondeleted: leave }
            }
        }
    }
}
