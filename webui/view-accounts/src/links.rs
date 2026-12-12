use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, Sheet};
use fgbudget_webui_model::{Account, BackendError, BankConnection, ProviderAccount, SyncState};
use fgbudget_webui_provider_backend::use_api;

use crate::apart::Apart;
use crate::link_load::{Stage, use_ask};
use crate::link_rows::OfferedList;
use crate::link_states::{AskingBank, Expired, LeaveConfirm, Silent, WaitingNote};
use crate::open::Open;
use crate::plan::{Choice, Unlinked, apply, plan, targets};
use crate::refusal::{bank_refusal, refused, say_refusal};
use crate::wait::link_wait_words;
use crate::write::put;

/// How many accounts a press of "Link" linked, for its toast.
pub(crate) fn linked_words(count: usize) -> String {
    match count {
        1 => "Linked 1 account".to_owned(),
        count => format!("Linked {count} accounts"),
    }
}

/// One bank: the accounts it offers and what each feeds. "Link" is its one action;
/// disconnecting is apart and asks first. The accounts are asked for once, when it opens:
/// the bridge allows few requests a day. A bank that keeps silent is not waited on for long.
#[component]
pub(crate) fn LinksSheet(
    connection: BankConnection,
    accounts: Vec<Account>,
    open: Signal<Option<Open>>,
) -> Element {
    let api = use_api();
    let mut open = open;
    let mut offered = use_signal(Vec::<ProviderAccount>::new);
    let mut choices = use_signal(Vec::<Choice>::new);
    let mut stage = use_signal(|| Stage::Loading);
    let ask = use_ask(stage);
    let mut is_busy = use_signal(|| false);
    let mut is_leaving = use_signal(|| false);
    let mut refusal = use_signal(|| None::<(String, bool)>);
    let (load_id, link_id, leave_id) = (
        connection.id.clone(),
        connection.id.clone(),
        connection.id.clone(),
    );
    let load = use_callback(move |()| {
        let (backend, connection_id, turn) = (api.backend(), load_id.clone(), ask.turn());
        ask.watch(turn);
        spawn(async move {
            let answer = backend.bank_accounts(&connection_id).await;
            // The sheet stopped waiting for this asking: a late answer changes nothing shown.
            if !ask.is_waiting_for(turn) {
                return;
            }
            match answer {
                Ok(found) if found.waiting => {
                    stage.set(Stage::Waiting(found.retry_after_secs));
                }
                Ok(found) if found.enabled => {
                    choices.set(vec![Choice::default(); found.accounts.len()]);
                    offered.set(found.accounts);
                    stage.set(Stage::Ready);
                }
                Ok(_) => {
                    refusal.set(Some(bank_refusal(&BackendError::FeatureDisabled)));
                    stage.set(Stage::Failed);
                }
                Err(error) => {
                    refusal.set(refused(api, &error));
                    stage.set(Stage::Failed);
                }
            }
        });
    });
    use_hook(move || load.call(()));
    let link = use_callback(move |()| {
        let steps = match plan(&offered.peek(), &choices.peek()) {
            Ok(steps) => steps,
            Err(problem) => return refusal.set(Some((problem, true))),
        };
        if steps.is_empty() || *is_busy.peek() {
            return;
        }
        let generation = api.session_generation();
        let is_current = move || api.session_generation() == generation;
        let (backend, connection_id, count) = (api.backend(), link_id.clone(), steps.len());
        is_busy.set(true);
        refusal.set(None);
        // Every chosen link is made even if the sheet is closed: half of them would be a puzzle.
        spawn_forever(async move {
            for step in steps {
                let index = step.index;
                let result = apply(&*backend, &connection_id, step, is_current).await;
                // A completion from the old budget cannot close, refresh or notify the new one.
                if !is_current() {
                    return;
                }
                match result {
                    Ok(account_id) => {
                        if let Ok(mut rows) = offered.try_write()
                            && let Some(row) = rows.get_mut(index)
                        {
                            row.account_id = Some(account_id);
                        }
                    }
                    Err(Unlinked { made, error }) => {
                        // A retry links the account already made rather than making another.
                        if let Some(made) = made
                            && let Ok(mut rows) = choices.try_write()
                            && let Some(row) = rows.get_mut(index)
                        {
                            row.target = made;
                        }
                        // What was linked before the refusal stays linked, and shows so.
                        api.changed();
                        put(is_busy, false);
                        return say_refusal(api, refusal, &error);
                    }
                }
            }
            api.changed();
            api.toast(linked_words(count));
            // Only the sheet that asked closes: another may be open by now.
            if put(is_busy, false) {
                put(open, None);
            }
        });
    });
    let name = connection.institution.clone();
    let leave = use_callback(move |()| {
        if *is_busy.peek() {
            return;
        }
        let (backend, connection_id, name) = (api.backend(), leave_id.clone(), name.clone());
        is_busy.set(true);
        refusal.set(None);
        spawn_forever(async move {
            match backend.disconnect_bank(&connection_id).await {
                Ok(()) => {
                    api.changed();
                    api.toast(format!("Disconnected {name}"));
                    if put(is_busy, false) {
                        put(open, None);
                    }
                }
                Err(error) => {
                    if put(is_busy, false) {
                        put(is_leaving, false);
                    }
                    say_refusal(api, refusal, &error);
                }
            }
        });
    });
    let (problem, note) = match refusal() {
        Some((message, true)) => (message, String::new()),
        Some((message, false)) => (String::new(), message),
        None => (String::new(), String::new()),
    };
    let options = targets(&accounts);
    let chosen = choices()
        .iter()
        .filter(|choice| !choice.target.is_empty())
        .count();
    let rows = offered();
    let has_unlinked = rows.iter().any(|row| row.account_id.is_none());
    let (reconnect_id, reconnect_name) = (connection.id.clone(), connection.institution.clone());
    // A waiting sheet has its own "Done": one way on, said once.
    let close_label = if matches!(stage(), Stage::Waiting(_)) {
        "Close"
    } else {
        "Done"
    };
    rsx! {
        Sheet {
            title: connection.institution.clone(),
            close_label,
            onclose: move |()| open.set(None),
            if is_leaving() {
                LeaveConfirm {
                    name: connection.institution.clone(),
                    is_busy: is_busy(),
                    onkeep: move |()| is_leaving.set(false),
                    onleave: move |()| leave.call(()),
                }
            } else if let Stage::Waiting(retry_after_secs) = stage() {
                WaitingNote { words: link_wait_words(retry_after_secs), onclose: move |()| open.set(None) }
            } else {
                if connection.state == SyncState::NeedsReconnect {
                    Expired {
                        onreconnect: move |()| {
                            open.set(Some(Open::Reconnect {
                                connection_id: reconnect_id.clone(),
                                name: reconnect_name.clone(),
                            }));
                        },
                    }
                }
                if !note.is_empty() {
                    p { class: "hint", id: "bank-note", role: "status", "{note}" }
                }
                if stage() == Stage::Loading {
                    AskingBank { waited_secs: ask.waited_secs() }
                } else if stage() == Stage::Silent {
                    Silent {}
                } else if stage() == Stage::Ready && rows.is_empty() {
                    p { class: "hint", id: "bank-empty", "This bank shares no accounts through this connection yet." }
                }
                OfferedList { connection_id: connection.id.clone(), accounts: accounts.clone(), options, offered, choices, refusal }
                if !problem.is_empty() {
                    p { class: "hint warn", id: "link-problem", role: "alert", "{problem}" }
                }
                if stage() == Stage::Silent || (stage() == Stage::Failed && !problem.is_empty()) {
                    div { class: "foot",
                        Button {
                            kind: ButtonKind::Quiet,
                            onclick: move |_| {
                                refusal.set(None);
                                ask.again();
                                load.call(());
                            },
                            "Try again"
                        }
                    }
                } else if has_unlinked {
                    div { class: "foot",
                        Button { is_busy: is_busy(), is_disabled: chosen == 0, onclick: move |_| link.call(()), "Link" }
                    }
                }
                if stage() != Stage::Loading {
                    Apart { label: "Disconnect this bank…", onclick: move |()| is_leaving.set(true) }
                }
            }
        }
    }
}
