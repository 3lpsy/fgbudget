use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::{Button, ButtonKind, Tag, Tone};
use fgbudget_webui_component_transactions::Selection;
use fgbudget_webui_model::{Proposal, ProposalState, ago};
use fgbudget_webui_provider_backend::use_api;

use crate::proposal_rows::ProposalRows;
use crate::proposal_words::origin_icon;

/// What a card says once its preview was replaced because the budget had moved.
pub const MOVED: &str = "The budget changed. This is what it would change now.";

/// One proposal: who or what proposed it, its note as text, what it would change, then
/// Approve and Reject. While cards are selected a waiting card is one press target; a
/// failed one stays to say why and can only be dismissed.
#[component]
pub fn ProposalCard(
    proposal: Proposal,
    /// The preview was replaced after an approval found the budget changed.
    #[props(default)]
    has_moved: bool,
    #[props(default)] is_busy: bool,
    selection: Selection,
    onapprove: EventHandler<String>,
    onreject: EventHandler<String>,
    ondismiss: EventHandler<String>,
) -> Element {
    let api = use_api();
    let when = ago(api.clock().now, proposal.created_at);
    let (icon, who) = (origin_icon(proposal.origin), proposal.proposer());
    let summary = proposal.preview.summary.clone();
    let is_waiting = proposal.is_pending();
    if selection.is_picking() && is_waiting {
        let is_picked = selection.picked().contains(&proposal.id);
        let (id, held) = (proposal.id.clone(), proposal.id.clone());
        return rsx! {
            article { class: "item prop picking", "aria-label": "Proposal: {summary}",
                button {
                    class: "pickrow",
                    r#type: "button",
                    "aria-pressed": "{is_picked}",
                    onpointerdown: move |_| selection.touch(held.clone()),
                    onclick: move |event| {
                        selection.pick(&id, event.modifiers().shift());
                    },
                    span { class: if is_picked { "ck on" } else { "ck" }, "aria-hidden": "true",
                        if is_picked {
                            Glyph { icon: Icon::Check, size: IconSize::Small }
                        }
                    }
                    span { class: "kind",
                        Glyph { icon, size: IconSize::Small }
                        "{who}"
                        span { class: "when", "{when}" }
                    }
                    span { class: "head",
                        span { "{summary}" }
                    }
                    if !proposal.note.is_empty() {
                        span { class: "meta", "{proposal.note}" }
                    }
                }
            }
        };
    }
    let (held, started) = (proposal.id.clone(), proposal.id.clone());
    let (approved, rejected, dismissed) = (
        proposal.id.clone(),
        proposal.id.clone(),
        proposal.id.clone(),
    );
    rsx! {
        article {
            class: "item prop",
            "aria-label": "Proposal: {summary}",
            "aria-busy": "{is_busy}",
            // A finger that rests on a card selects it; so does a press with a modifier held.
            onpointerdown: move |event| {
                if is_waiting && event.pointer_type() != "mouse" {
                    selection.touch(held.clone());
                }
            },
            onpointerup: move |_| selection.lift(),
            onpointercancel: move |_| selection.lift(),
            onclick: move |event| {
                let modifiers = event.modifiers();
                if is_waiting && (modifiers.ctrl() || modifiers.meta() || modifiers.shift()) {
                    selection.start_with(&started);
                }
            },
            div { class: "kind",
                Glyph { icon, size: IconSize::Small }
                "{who}"
                if proposal.state == ProposalState::Failed {
                    Tag { tone: Tone::Warn, "Failed" }
                }
                span { class: "when", "{when}" }
            }
            div { class: "head",
                span { "{summary}" }
            }
            if !proposal.note.is_empty() {
                p { class: "note", "{proposal.note}" }
            }
            if has_moved && is_waiting {
                p { class: "hint warn moved", role: "status", "{MOVED}" }
            }
            if let Some(reason) = proposal.reason.as_ref().filter(|_| !is_waiting) {
                p { class: "hint warn", role: "alert", "{reason}" }
            }
            ProposalRows { preview: proposal.preview.clone() }
            if is_waiting && api.is_writer() {
                div { class: "acts",
                    Button { is_busy, onclick: move |_| onapprove.call(approved.clone()), "Approve" }
                    Button { kind: ButtonKind::Quiet, is_disabled: is_busy, onclick: move |_| onreject.call(rejected.clone()), "Reject" }
                }
            } else if !is_waiting {
                div { class: "acts",
                    Button { kind: ButtonKind::Quiet, onclick: move |_| ondismiss.call(dismissed.clone()), "Dismiss" }
                }
            }
        }
    }
}
