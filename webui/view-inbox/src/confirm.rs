use dioxus::prelude::*;
use fgbudget_webui_component_inbox::{clash_words, filed_toast, held};
use fgbudget_webui_component_kit::{Button, ButtonKind, PickOption, Picks, Sheet};
use fgbudget_webui_component_transactions::Selection;
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{
    Id, InboxBulkAction, InboxBulkDone, InboxBulkInput, InboxItem, InboxKind, Skipped, done_words,
};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::{use_api, use_write};

use crate::always::{ensure_categories, is_lasting, seen, with_always};
use crate::ticks::{TickList, TickRow};

/// One answer about to be given to several items, waiting for a yes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Asked {
    pub items: Vec<InboxItem>,
    pub action: InboxBulkAction,
}

/// The category `action` files `item` under and its name, or nothing when it files none or
/// the answer does not fit the item.
pub(crate) fn filed_under(
    item: &InboxItem,
    action: &InboxBulkAction,
    categories: &[PickOption],
) -> Option<(Id, String)> {
    match (action, &item.kind) {
        (InboxBulkAction::Accept { .. }, _) => item
            .sure_suggestion()
            .map(|sure| (sure.category_id.clone(), sure.category_name.clone())),
        (InboxBulkAction::Categorize { category_id, .. }, InboxKind::Categorize { .. }) => {
            let name = categories
                .iter()
                .find(|option| option.value == *category_id);
            Some((
                category_id.clone(),
                name.map(|n| n.label.clone()).unwrap_or_default(),
            ))
        }
        _ => None,
    }
}

/// Whether the server would take `action` for `item`, so the sheet lists only what it changes.
pub(crate) fn is_fit(item: &InboxItem, action: &InboxBulkAction) -> bool {
    match action {
        InboxBulkAction::Accept { .. } => item.sure_suggestion().is_some(),
        InboxBulkAction::Categorize { .. } => matches!(item.kind, InboxKind::Categorize { .. }),
        InboxBulkAction::KeepBoth => matches!(item.kind, InboxKind::Duplicate { .. }),
        InboxBulkAction::Dismiss => true,
    }
}

/// The confirm button: what it does and to how many.
pub(crate) fn confirm_words(action: &InboxBulkAction, count: usize) -> String {
    match action {
        InboxBulkAction::Accept { .. } | InboxBulkAction::Categorize { .. } => {
            format!("File {count}")
        }
        InboxBulkAction::KeepBoth => format!("Keep both of {count}"),
        InboxBulkAction::Dismiss => format!("Dismiss {count}"),
    }
}

/// An item as the sheet lists it: the payee, the amount, and where the answer files it.
pub(crate) fn tick_row(
    item: &InboxItem,
    action: &InboxBulkAction,
    categories: &[PickOption],
) -> TickRow {
    let detail = match filed_under(item, action, categories) {
        Some((_, name)) if matches!(action, InboxBulkAction::Accept { .. }) => {
            format!("{name}, sure")
        }
        Some((_, name)) => name,
        None => item.transaction.account_name.clone(),
    };
    TickRow {
        id: item.id.clone(),
        title: item.transaction.payee_name.clone(),
        figure: amount(item.transaction.amount),
        detail,
    }
}

fn verb(action: &InboxBulkAction) -> &'static str {
    match action {
        InboxBulkAction::Accept { .. } | InboxBulkAction::Categorize { .. } => "Filed",
        InboxBulkAction::KeepBoth => "Kept both of",
        InboxBulkAction::Dismiss => "Dismissed",
    }
}

/// Before one answer goes to several items: each row with a tick so some can be left out,
/// the count on the button, and for a filing "always" beside it. The toast that follows
/// undoes a filing.
#[component]
pub(crate) fn ConfirmSheet(
    asked: Asked,
    categories: Picks,
    selection: Selection,
    onclose: EventHandler<()>,
) -> Element {
    let (api, write) = (use_api(), use_write());
    let left_out = use_signal(Vec::<Id>::new);
    let rows: Vec<InboxItem> = asked
        .items
        .iter()
        .filter(|item| is_fit(item, &asked.action))
        .cloned()
        .collect();
    let misfits = asked.items.len() - rows.len();
    let ticked: Vec<InboxItem> = rows
        .iter()
        .filter(|item| !left_out().contains(&item.id))
        .cloned()
        .collect();
    let count = ticked.len();
    let is_filing = matches!(
        asked.action,
        InboxBulkAction::Accept { .. } | InboxBulkAction::Categorize { .. }
    );
    let rules = use_backend_resource(|backend| async move { backend.rules().await });
    let filed: Vec<(InboxItem, Id)> = ticked
        .iter()
        .filter_map(|item| {
            Some((
                item.clone(),
                filed_under(item, &asked.action, &categories)?.0,
            ))
        })
        .collect();
    // "Always" waits for the rules to say what it changes; unreadable, it makes rules as before.
    let looked = match rules.state() {
        ResourceState::Ready(rules) => Some(seen(&filed, &rules)),
        ResourceState::Failed(_) => Some(seen(&filed, &[])),
        ResourceState::Loading => None,
    };
    let warning = looked.as_deref().and_then(|rows| {
        let payees: Vec<_> = rows
            .iter()
            .map(|(item, _, found)| (item.transaction.payee_name.clone(), found.clone()))
            .collect();
        clash_words(&payees)
    });
    let done = use_callback(move |()| {
        // Asked from the selection, the answered rows are no longer selected.
        if selection.is_picking() {
            selection.pick_all(Vec::new());
        }
        onclose.call(());
    });
    let (action, chosen, sighted) = (asked.action.clone(), ticked.clone(), looked.clone());
    let send = use_callback(move |is_always: bool| {
        let always = sighted.clone().filter(|_| is_always);
        // One call: the server files every row and gives each payee its rule in one write.
        let call = InboxBulkInput {
            ids: chosen.iter().map(|item| item.id.clone()).collect(),
            action: if always.is_some() {
                with_always(&action)
            } else {
                action.clone()
            },
        };
        let lasting = always.as_deref().is_some_and(is_lasting);
        let has_filed = !filed.is_empty();
        let (backend, said, items) = (api.backend(), verb(&action), chosen.clone());
        write.submit(
            async move {
                if let Some(rows) = &always {
                    ensure_categories(rows)?;
                }
                backend.bulk_inbox(call).await
            },
            move |all: &InboxBulkDone| {
                api.know_inbox_counts(all.counts);
                let words = done_words(said, all.applied, &all.skipped);
                if !has_filed {
                    return words;
                }
                let is_skipped = |id: &Id| all.skipped.iter().any(|row: &Skipped| row.id == *id);
                let rows: Vec<_> = items
                    .iter()
                    .filter(|item| !is_skipped(&item.id))
                    .map(held)
                    .collect();
                let words = if lasting && all.applied > 0 {
                    format!("{words}, now and from now on")
                } else {
                    words
                };
                filed_toast(api, words, rows, all.rules.clone());
                String::new()
            },
            done,
        );
    });
    let ticks: Vec<TickRow> = rows
        .iter()
        .map(|item| tick_row(item, &asked.action, &categories))
        .collect();
    rsx! {
        Sheet { title: "{confirm_words(&asked.action, rows.len())}?", onclose,
            if misfits > 0 {
                p { class: "hint", id: "confirm-misfits", "{misfits} of the selected cannot take this answer and stay as they are." }
            }
            TickList { rows: ticks, left_out }
            if let Some(warning) = warning.filter(|_| is_filing) {
                p { class: "hint", id: "confirm-rules", role: "status", "{warning}" }
            }
            if !write.problem().is_empty() {
                p { class: "hint warn", role: "alert", id: "confirm-refused", "Not done. {write.problem()}" }
            }
            div { class: "foot",
                Button { is_disabled: count == 0, is_busy: write.is_busy(), onclick: move |_| send.call(false), "{confirm_words(&asked.action, count)}" }
                if is_filing {
                    Button { kind: ButtonKind::Quiet, is_disabled: count == 0 || write.is_busy() || looked.is_none(), onclick: move |_| send.call(true), "Accept always" }
                }
            }
        }
    }
}
