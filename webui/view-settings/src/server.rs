use dioxus::prelude::*;
use fgbudget_webui_component_kit::{Section, Tag, Tone};
use fgbudget_webui_hook_resource::use_backend_resource;
use fgbudget_webui_provider_backend::{SessionState, use_api};

use crate::server_words::{job_label, job_line, run_line, switches, vitals};
use crate::setting::loaded;

#[component]
pub(crate) fn Server() -> Element {
    let found = use_backend_resource(|backend| async move { backend.about().await });
    let about = match loaded(found, "Server") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    rsx! {
        Section { title: "Server",
            for switch in switches(&about.features) {
                div { key: "{switch.name}", class: "rw one", "data-switch": "{switch.name}",
                    span { class: "p", "{switch.name}" }
                    span { class: "r",
                        Tag { tone: if switch.is_on { Tone::Accent } else { Tone::Plain }, if switch.is_on { "On" } else { "Off" } }
                    }
                }
            }
        }
    }
}

#[component]
pub(crate) fn ServerStatus() -> Element {
    let found = use_backend_resource(|backend| async move { backend.status().await });
    let status = match loaded(found, "Server Status") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    rsx! {
        Section { title: "Server Status",
            for (label, value) in vitals(&status) {
                div { key: "{label}", class: "rw one", "data-vital": "{label}",
                    span { class: "p", "{label}" }
                    span { class: "r", "{value}" }
                }
            }
        }
    }
}

#[component]
pub(crate) fn ServerJobs() -> Element {
    let api = use_api();
    let now = api.clock().now;
    let active_budget = match api.session() {
        SessionState::SignedIn(session) => session.budget,
        _ => None,
    };
    let found = use_backend_resource(|backend| async move { backend.status().await });
    let status = match loaded(found, "Server Jobs") {
        Ok(value) => value,
        Err(ui) => return ui,
    };
    let budget = active_budget.and_then(|budget| {
        status
            .budgets
            .iter()
            .find(|row| row.budget_id == budget.id)
            .map(|row| (budget.name, row.clone()))
    });
    rsx! {
        Section { title: "Server Jobs",
            details { id: "background-jobs",
                summary { "Background Jobs" }
                p { class: "body dim", "Latest runs across the server." }
                for job in status.jobs {
                    div { key: "{job.name}", class: "rw", "data-job": "{job.name}",
                        span { class: "p", "{job_label(&job.name)}" }
                        span { class: "r",
                            if job.running { Tag { tone: Tone::Accent, "Running" } }
                            else if job.last_ok == Some(false) { Tag { tone: Tone::Warn, "Failed" } }
                        }
                        span { class: if job.last_ok == Some(false) { "c warn" } else { "c" }, "{job_line(&job, now)}" }
                    }
                }
            }
            details { id: "budget-jobs",
                summary { "Jobs for this budget" }
                if let Some((name, budget)) = budget {
                    p { class: "body dim", "{name}" if budget.running { " · Running" } }
                    for job in budget.jobs {
                        div { key: "{job.name}", class: "rw", "data-budget-job": "{job.name}",
                            span { class: "p", "{job_label(&job.name)}" }
                            span { class: if job.last_ok == Some(false) { "c warn" } else { "c" }, "{run_line(job.last_run_at, job.last_ok, job.next_run_at, now)}" }
                        }
                    }
                } else { p { class: "body dim", "No job status recorded for this budget." } }
            }
        }
    }
}
