use dioxus::prelude::*;
use fgbudget_webui_component_kit::Tag;
use fgbudget_webui_model::{ReferenceDocument, ReferenceJob};
use fgbudget_webui_sitemap::path;

use crate::words::{document_line, job_tone, job_words, range_words, state_tone};

/// One document: its title over its size and lifespan, and its state.
#[component]
pub(crate) fn DocumentRow(document: ReferenceDocument) -> Element {
    let tone = state_tone(document.state);
    rsx! {
        Link { class: "rw rdoc", to: path::reference(&document.id),
            span { class: "p trunc", "{document.title}" }
            span { class: "c trunc", "{document_line(&document)}" }
            span { class: "r",
                Tag { tone, "{document.state.label()}" }
            }
        }
    }
}

/// One job over a document: the days it looked at, and how it went.
#[component]
pub(crate) fn JobRow(job: ReferenceJob) -> Element {
    let tone = job_tone(job.state);
    rsx! {
        Link { class: "rw rdoc", to: path::reference_job(&job.id),
            span { class: "p trunc", "{range_words(&job)}" }
            span { class: "c trunc", "{job_words(&job)}" }
            span { class: "r",
                Tag { tone, "{job.state.label()}" }
            }
        }
    }
}
