use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, Field, RangeSheet, Select, Toggle, options};
use fgbudget_webui_model::{
    Account, BankConnection, BankRangeExport, BankRangeExportInput, BankRangeInput, BankRangeSync,
    Id,
};
use fgbudget_webui_provider_backend::use_api;

use crate::open::Open;
use crate::range_result::{ExportResult, SyncResult};
use crate::range_words::{RangeTool, default_span, span};
use crate::refusal::say_refusal;
use crate::write::put;

/// What a range read answered.
#[derive(Debug, Clone, PartialEq)]
enum Done {
    Synced(BankRangeSync),
    Exported(BankRangeExport),
}

/// Whether an export asks for rows the bank has not posted: the value and what it says.
const PENDING_CHOICES: [(&str, &str); 3] = [
    ("", "As the server imports"),
    ("yes", "Include pending"),
    ("no", "Posted only"),
];

/// One account a range may be read for, on unless the person turns it off.
#[component]
fn AccountChoice(account: Account, left_out: Signal<Vec<Id>>) -> Element {
    let mut left_out = left_out;
    let id = account.id.clone();
    let is_on = !left_out().contains(&account.id);
    rsx! {
        div { class: "field rfv",
            span { class: "lab", "{account.name}" }
            Toggle {
                label: "Include {account.name}",
                is_on,
                onchange: move |is_on: bool| {
                    let mut out = left_out.write();
                    out.retain(|held| *held != id);
                    if !is_on {
                        out.push(id.clone());
                    }
                },
            }
        }
    }
}

/// "Sync range" and "Export range": a span of days and the accounts of one connection to
/// read it for, in the sheet the log's time range uses. It stays open with what the bank
/// answered, so the result is read beside what was asked.
#[component]
pub(crate) fn RangeToolSheet(
    tool: RangeTool,
    connections: Vec<BankConnection>,
    accounts: Vec<Account>,
    open: Signal<Option<Open>>,
) -> Element {
    let api = use_api();
    let mut open = open;
    let (first_from, first_to) = default_span(api.clock().today);
    let mut from = use_signal(|| first_from);
    let mut to = use_signal(|| first_to);
    let first = connections.first().map(|one| one.id.clone());
    let mut connection_id = use_signal(|| first.unwrap_or_default());
    let mut left_out = use_signal(Vec::<Id>::new);
    let mut pending = use_signal(String::new);
    let mut is_busy = use_signal(|| false);
    let mut refusal = use_signal(|| None::<(String, bool)>);
    let mut done = use_signal(|| None::<Done>);
    let asked = connection_id();
    let fed: Vec<Account> = accounts
        .iter()
        .filter(|account| account.sync.connection_id.as_deref() == Some(asked.as_str()))
        .cloned()
        .collect();
    let fed_ids: Vec<Id> = fed.iter().map(|account| account.id.clone()).collect();
    let chosen = fed_ids.iter().filter(|id| !left_out().contains(id)).count();
    let submit = use_callback(move |()| {
        let Ok(Some((day_from, day_to))) = span(&from.peek(), &to.peek()) else {
            return;
        };
        let out = left_out.peek().clone();
        let ids: Vec<Id> = fed_ids
            .iter()
            .filter(|id| !out.contains(id))
            .cloned()
            .collect();
        if ids.is_empty() || *is_busy.peek() {
            return;
        }
        // Every account of the connection is said by leaving the list out.
        let account_ids = (ids.len() < fed_ids.len()).then_some(ids);
        let include_pending = match pending.peek().as_str() {
            "yes" => Some(true),
            "no" => Some(false),
            _ => None,
        };
        let (backend, id) = (api.backend(), connection_id.peek().clone());
        is_busy.set(true);
        refusal.set(None);
        done.set(None);
        // The read spends a request, so it runs to its end even if the sheet is closed.
        spawn_forever(async move {
            let answer = match tool {
                RangeTool::Sync => {
                    let input = BankRangeInput {
                        from: day_from,
                        to: day_to,
                        account_ids,
                    };
                    let synced = backend.sync_bank_range(&id, input).await;
                    synced.map(Done::Synced)
                }
                RangeTool::Export => {
                    let input = BankRangeExportInput {
                        from: day_from,
                        to: day_to,
                        account_ids,
                        include_pending,
                    };
                    let exported = backend.export_bank_range(&id, input).await;
                    exported.map(Done::Exported)
                }
            };
            put(is_busy, false);
            match answer {
                Ok(answer) => {
                    api.changed();
                    if !put(done, Some(answer)) && tool == RangeTool::Sync {
                        api.toast("Range synced");
                    }
                }
                Err(error) => say_refusal(api, refusal, &error),
            }
        });
    });
    let message = match span(&from(), &to()) {
        Err(problem) => problem.to_owned(),
        Ok(_) => String::new(),
    };
    let can_run = matches!(span(&from(), &to()), Ok(Some(_))) && chosen > 0;
    let (problem, note) = match refusal() {
        Some((message, true)) => (message, String::new()),
        Some((message, false)) => (String::new(), message),
        None => (String::new(), String::new()),
    };
    let named = connections
        .iter()
        .map(|one| (one.id.clone(), one.institution.clone()));
    let choices = options(named);
    rsx! {
        RangeSheet {
            title: tool.title(),
            id: "bank-range",
            kind: "date",
            from: from(),
            to: to(),
            message,
            onfrom: move |typed| from.set(typed),
            onto: move |typed| to.set(typed),
            onclose: move |()| open.set(None),
            foot: rsx! {
                Button { is_busy: is_busy(), is_disabled: !can_run, onclick: move |_| submit.call(()), "{tool.action()}" }
            },
            if connections.len() > 1 {
                Field { label: "Connection", for_id: "bank-range-connection",
                    Select {
                        id: "bank-range-connection",
                        label: "Which connection to ask",
                        options: choices,
                        value: asked.clone(),
                        onchange: move |id: String| {
                            left_out.set(Vec::new());
                            done.set(None);
                            connection_id.set(id);
                        },
                    }
                }
            }
            div { role: "group", "aria-label": "Accounts",
                for account in fed.clone() {
                    AccountChoice { key: "{account.id}", account, left_out }
                }
            }
            if tool == RangeTool::Export {
                Field { label: "Pending", for_id: "bank-range-pending",
                    Select {
                        id: "bank-range-pending",
                        label: "Whether to ask for pending rows",
                        options: options(PENDING_CHOICES),
                        value: pending(),
                        onchange: move |chosen: String| pending.set(chosen),
                    }
                }
            }
            p { class: "hint", "{tool.hint()}" }
            if !note.is_empty() {
                p { class: "hint", id: "bank-note", role: "status", "{note}" }
            }
            if !problem.is_empty() {
                p { class: "hint warn", id: "range-problem", role: "alert", "{problem}" }
            }
            {
                match done() {
                    Some(Done::Synced(result)) => rsx! {
                        SyncResult { result, accounts: fed.clone() }
                    },
                    Some(Done::Exported(result)) => rsx! {
                        ExportResult { result, accounts: fed.clone() }
                    },
                    None => rsx! {},
                }
            }
        }
    }
}
