use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, ButtonKind};
use fgbudget_webui_model::{InboxRescanDone, InboxRescanSkipReason};
use fgbudget_webui_provider_backend::use_api;

pub const RESCAN_MAX: usize = 20;

#[component]
pub fn RescanButton(ids: Vec<String>, #[props(default)] is_icon: bool) -> Element {
    let api = use_api();
    let mut busy = use_signal(|| false);
    let disabled = ids.is_empty() || ids.len() > RESCAN_MAX;
    let send = move |event: MouseEvent| {
        event.stop_propagation();
        if *busy.peek() || disabled {
            return;
        }
        busy.set(true);
        let (backend, ids) = (api.backend(), ids.clone());
        api.run(
            async move {
                let answer = backend.rescan_inbox(ids).await;
                if let Ok(mut busy) = busy.try_write() {
                    *busy = false;
                }
                answer
            },
            move |done| {
                api.know_inbox_counts(done.counts);
                api.toast(rescan_words(&done));
            },
        );
    };
    if !api.is_writer() {
        return rsx! {};
    }
    let is_busy = busy();
    if is_icon {
        let label = if is_busy {
            "Rescanning suggestion"
        } else {
            "Rescan suggestion"
        };
        rsx! {
            button {
                class: "icbtn rescan-icon", r#type: "button", disabled,
                title: "{label}", "aria-label": "{label}",
                "aria-disabled": is_busy.then_some("true"),
                "aria-busy": is_busy.then_some("true"),
                onpointerdown: move |event| event.stop_propagation(),
                onclick: send,
                if is_busy { span { class: "spin", "aria-hidden": "true" } }
                else { Glyph { icon: Icon::Sync, size: IconSize::Small } }
            }
        }
    } else {
        rsx! { Button { kind: ButtonKind::Quiet, is_busy, is_disabled: disabled,
        id: "sel-rescan", onclick: send, "Rescan" } }
    }
}

pub(crate) fn rescan_words(done: &InboxRescanDone) -> String {
    let mut words = format!("Rescanned {}", done.refreshed);
    for (reason, label) in [
        (InboxRescanSkipReason::ModelFailed, "model failed"),
        (InboxRescanSkipReason::Changed, "changed meanwhile"),
        (InboxRescanSkipReason::NotFound, "no longer waiting"),
        (InboxRescanSkipReason::NotApplicable, "cannot be rescanned"),
        (InboxRescanSkipReason::WrongKind, "not categorization items"),
    ] {
        let count = done
            .skipped
            .iter()
            .filter(|skip| skip.reason == reason)
            .count();
        if count > 0 {
            words.push_str(&format!(". {count} skipped: {label}"));
        }
    }
    words
}
