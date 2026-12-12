use dioxus::prelude::*;
use fgbudget_webui_component_icons::Icon;
use fgbudget_webui_component_kit::{EmptyState, Section, Stale, Tag, Tone};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{ReferenceDecidedBy, ReferenceJob, ReferenceJobState};
use fgbudget_webui_provider_backend::sleep;
use fgbudget_webui_sitemap::path;

use crate::choices::{Choices, use_choices};
use crate::page::waiting;
use crate::words::{job_tone, job_words, range_words};

/// How often a running job is asked about again.
const POLL_MS: u32 = 2_000;

/// One figure of the counts: what it is over its value.
#[component]
fn Count(#[props(into)] label: String, #[props(into)] id: String, value: u32) -> Element {
    rsx! {
        div {
            span { "{label}" }
            span { id: "{id}", "{value}" }
        }
    }
}

/// What the job decided, one row per transaction: the line it tied, the category and how.
#[component]
fn Results(job: ReferenceJob, choices: Choices) -> Element {
    rsx! {
        Section { title: "Decisions", total: "{job.results.len()}",
            if job.results.is_empty() {
                p { class: "body hint", id: "reference-no-results", "Nothing to change." }
            }
            for result in job.results.clone() {
                div { key: "{result.transaction_id}", class: "rw rres",
                    span { class: "p trunc", "{result.entry.clone().unwrap_or_default()}" }
                    span { class: "c trunc",
                        match result.decided_by {
                            ReferenceDecidedBy::Rule => format!("{} by a rule", choices.name_of(&result.category_id)),
                            ReferenceDecidedBy::Model => format!("{} by the model", choices.name_of(&result.category_id)),
                        }
                    }
                    span { class: "r",
                        if result.is_proposed {
                            Tag { "Proposed" }
                        } else {
                            Tag { tone: Tone::Warn, "Not proposed" }
                        }
                    }
                }
            }
        }
    }
}

/// `/reference/jobs/:id`: one job, asked about again every two seconds while it runs, then
/// what it tied and decided and where its proposals wait.
#[component]
pub fn ReferenceJobPage(id: String) -> Element {
    let asked = id.clone();
    let mut job = use_backend_resource(move |backend| {
        let id = asked.clone();
        async move { backend.reference_job(&id).await }
    });
    let choices = use_choices();
    use_future(move || async move {
        loop {
            sleep(POLL_MS).await;
            match job.state() {
                ResourceState::Ready(found) if found.state != ReferenceJobState::Running => break,
                ResourceState::Failed(_) => break,
                _ => job.restart(),
            }
        }
    });
    let retry = use_callback(move |()| job.restart());
    let stale = job.reload_error();
    let state = job.state();
    if let ResourceState::Failed(error) = &state
        && error.is_not_found()
    {
        return rsx! {
            div { class: "page refp",
                EmptyState { icon: Icon::Search, title: "No such job", text: "Its document may have been deleted.",
                    Link { class: "btn", to: path::REFERENCE, "All documents" }
                }
            }
        };
    }
    if let Some(shown) = waiting(&state, retry) {
        return rsx! {
            div { class: "page refp", {shown} }
        };
    }
    let ResourceState::Ready(found) = state else {
        return rsx! {};
    };
    let counts = found.counts.clone();
    let is_done = found.state == ReferenceJobState::Done;
    rsx! {
        div { class: "page refp",
            p { class: "catk",
                Link { class: "link", to: path::reference(&found.document_id), "The document" }
            }
            if let Some(error) = stale {
                Stale { message: error.to_string() }
            }
            section { class: "band rhead", "aria-label": "Reference job",
                div {
                    div { class: "lbl", "Reference job" }
                    h1 { class: "cattl", "{range_words(&found)}" }
                    div { class: "rtags",
                        Tag { tone: job_tone(found.state), "{found.state.label()}" }
                        span { class: "hint", id: "reference-job-words", role: "status", "{job_words(&found)}" }
                    }
                }
                div { class: "rfig",
                    Count { label: "Transactions looked at", id: "reference-in-scope", value: counts.in_scope }
                    Count { label: "Lines tied", id: "reference-tied", value: counts.tied }
                    Count { label: "Unclear lines", id: "reference-unclear", value: counts.unclear }
                    Count { label: "By a rule", id: "reference-by-rule", value: counts.by_rule }
                    Count { label: "By the model", id: "reference-by-model", value: counts.by_model }
                    Count { label: "Already so", id: "reference-unchanged", value: counts.unchanged }
                    Count { label: "Proposed", id: "reference-proposed", value: counts.proposed }
                    if counts.model_failed > 0 {
                        Count { label: "Model failed", id: "reference-model-failed", value: counts.model_failed }
                    }
                }
            }
            if is_done && !found.proposal_ids.is_empty() {
                p { class: "body hint", id: "reference-proposals",
                    "Its proposals wait in the "
                    Link { class: "link", to: path::INBOX, "inbox" }
                    " for you to approve."
                }
            }
            if is_done {
                Results { job: found.clone(), choices }
            }
        }
    }
}
