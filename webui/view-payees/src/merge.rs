use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{
    Button, ButtonKind, Field, FormProblem, Options, PickOption, Picker,
};
use fgbudget_webui_model::{MergePayeesInput, Payee};
use fgbudget_webui_provider_backend::{use_api, use_write};

/// The payees `id` can be merged into: every other one, by name.
pub(crate) fn merge_targets(all: &[Payee], id: &str) -> Options {
    let mut targets: Options = all
        .iter()
        .filter(|payee| payee.id != id)
        .map(|payee| (payee.id.clone(), payee.name.clone()))
        .collect();
    targets.sort_by_key(|(_, name)| name.to_lowercase());
    targets
}

/// Folds this payee into another: its transactions and rules take the other's name and this
/// one goes. For the same shop spelled two ways.
#[component]
pub(crate) fn MergeSection(payee: Payee, targets: Options, onclose: EventHandler<()>) -> Element {
    let api = use_api();
    let mut into = use_signal(String::new);
    let write = use_write();
    let choices: Vec<PickOption> = targets.iter().cloned().map(PickOption::from).collect();
    let merge = move |_| {
        let target = into.peek().clone();
        let Some((_, kept)) = targets.iter().find(|(id, _)| *id == target) else {
            return;
        };
        let (backend, input) = (
            api.backend(),
            MergePayeesInput {
                payee_ids: vec![payee.id.clone()],
            },
        );
        let said = format!("Merged {} into {kept}", payee.name);
        write.submit(
            async move { backend.merge_payees(&target, input).await },
            move |()| said,
            onclose,
        );
    };
    rsx! {
        Field { label: "Merge into", for_id: "merge-into",
            Picker {
                id: "merge-into",
                label: "Merge into",
                placeholder: "Choose a payee",
                options: choices,
                value: into(),
                onchange: move |chosen| into.set(chosen),
            }
        }
        FormProblem { text: write.problem() }
        div { class: "acts",
            Button { kind: ButtonKind::Quiet, icon: Icon::Swap, is_disabled: into().is_empty(), is_busy: write.is_busy(), onclick: merge, "Merge" }
        }
    }
}
