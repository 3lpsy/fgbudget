use dioxus::prelude::*;
use fgbudget_webui_model::{ReferenceState, ReferenceSummary};

use fgbudget_webui_money::grouped;

/// The page's top: how many documents are in use, the rest by state, and the limits.
#[component]
pub(crate) fn SummaryBand(summary: ReferenceSummary) -> Element {
    let used = summary.active + summary.expiring;
    let rest = [
        ReferenceState::Expiring,
        ReferenceState::Stale,
        ReferenceState::Done,
    ];
    let limit = format!(
        "{} of {} kept",
        summary.total(),
        grouped(u64::from(summary.max_documents))
    );
    rsx! {
        section { class: "band rsum", "aria-label": "Reference data summary",
            div {
                div { class: "lbl", "In use" }
                div { class: "fig", id: "reference-used", "{used}" }
            }
            div { class: "rfig",
                for state in rest {
                    div { key: "{state.as_str()}",
                        span { "{state.label()}" }
                        span { id: "reference-count-{state.as_str()}", "{summary.count(state)}" }
                    }
                }
                div {
                    span { "Documents" }
                    span { id: "reference-limit", "{limit}" }
                }
            }
            if !summary.is_proposals_on {
                p { class: "hint rnote", id: "reference-no-proposals",
                    "Proposals are off on this server, so documents give context but jobs cannot run."
                }
            }
        }
    }
}
