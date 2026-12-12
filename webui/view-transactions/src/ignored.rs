use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Button, ButtonKind, FormProblem};
use fgbudget_webui_hook_resource::{Loaded, use_backend_resource};
use fgbudget_webui_model::{Date, IgnoredTransaction, Page, PageRequest};
use fgbudget_webui_money::amount;
use fgbudget_webui_provider_backend::{SessionState, use_api, use_write};

#[component]
pub(crate) fn IgnoredList() -> Element {
    let mut cursors = use_signal(Vec::<String>::new);
    let list = use_backend_resource(move |backend| {
        let page = PageRequest {
            size: Some(25),
            after: cursors.read().last().cloned(),
        };
        async move { backend.ignored_transactions(page).await }
    });
    let previous = !cursors.read().is_empty();
    rsx! {
        section { aria_label: "Ignored transactions",
            div { class: "sec", h2 { "Ignored transactions" } }
            Loaded { resource: list, rows: 3,
                ready: move |page: Page<IgnoredTransaction>| rsx! {
                    if page.items.is_empty() {
                        p { class: "body hint", "No ignored transactions on this page." }
                    }
                    for row in page.items {
                        IgnoredRow { key: "{row.id}", row }
                    }
                    div { class: "ignore-pages",
                        if previous {
                            Button { kind: ButtonKind::Quiet, onclick: move |_| { cursors.write().pop(); }, "Previous page" }
                        }
                        if let Some(next) = page.next {
                            Button { kind: ButtonKind::Quiet, onclick: move |_| cursors.write().push(next.clone()), "Next page" }
                        }
                    }
                },
            }
        }
    }
}

#[component]
fn IgnoredRow(row: IgnoredTransaction) -> Element {
    let (api, write) = (use_api(), use_write());
    let origin = use_signal(move || match api.session() {
        SessionState::SignedIn(session) => session.budget.map(|budget| budget.id),
        _ => None,
    });
    let id = row.id;
    let date = row
        .date
        .parse::<Date>()
        .map(Date::for_input)
        .unwrap_or(row.date);
    let name = if row.payee_name.is_empty() {
        "No payee"
    } else {
        &row.payee_name
    };
    let restore = move |_| {
        let Some(budget) = origin() else { return };
        let (id, backend) = (id.clone(), api.backend());
        write.submit(
            async move { backend.restore_transaction(&budget, &id).await },
            |()| "Transaction restored".into(),
            EventHandler::default(),
        );
    };
    rsx! {
        div { class: "rw ignore-row",
            span { class: "p", "{name}" }
            div { class: "r",
                span { class: "n", "{amount(row.amount)}" }
                if api.is_writer() {
                    Button { kind: ButtonKind::Quiet, is_busy: write.is_busy(), onclick: restore, "Restore" }
                }
            }
            span { class: "c", "{date} · {row.account_name}"
                if row.member_count > 1 { " · {row.member_count} linked rows" }
            }
        }
        FormProblem { text: write.problem() }
    }
}
