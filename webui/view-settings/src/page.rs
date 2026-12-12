use dioxus::prelude::*;
use fgbudget_webui_provider_backend::{SessionState, use_api};

use crate::categorization::Categorization;
use crate::config::{Group, PlainSection, use_config_provider};
use crate::keys::ApiKeys;
use crate::sections::{About, Activity, Banks, People};
use crate::server::{Server, ServerJobs, ServerStatus};

#[derive(Clone, Copy, PartialEq)]
enum Part {
    People,
    Keys,
    Banks,
    Mcp,
    Assistant,
    Reference,
    Mail,
    MailAnalysis,
    Proposals,
    Recurring,
    Formatting,

    Categorization,
    Server,
    ServerStatus,
    ServerJobs,
    General,
    SignIn,
    Http,
    Storage,
    Logging,
    Worker,
    Activity,
    About,
}

const PARTS: [(Part, &str, &str); 23] = [
    (Part::People, "people", "People"),
    (Part::Keys, "api-keys", "API keys"),
    (Part::Banks, "bank-connections", "Bank connections"),
    (Part::Mcp, "mcp", "MCP"),
    (
        Part::Categorization,
        "ai-categorization",
        "AI categorization",
    ),
    (Part::Assistant, "assistant", "Assistant"),
    (Part::Reference, "reference-data", "Reference Data"),
    (Part::Mail, "received-mail", "Received Mail"),
    (Part::MailAnalysis, "ai-mail-analysis", "AI Mail Analysis"),
    (Part::Proposals, "proposals", "Proposals"),
    (Part::Recurring, "recurring", "Recurring"),
    (Part::Formatting, "formatting", "Budget formatting"),
    (Part::Server, "server", "Server"),
    (Part::ServerStatus, "server-status", "Server Status"),
    (Part::ServerJobs, "server-jobs", "Server Jobs"),
    (Part::General, "general", "General"),
    (Part::SignIn, "sign-in", "Sign-in"),
    (Part::Http, "http", "HTTP"),
    (Part::Storage, "storage", "Storage and backups"),
    (Part::Logging, "logging", "Logging and tracing"),
    (Part::Worker, "worker", "Worker and cleanup"),
    (Part::Activity, "activity", "Activity"),
    (Part::About, "about", "About"),
];

impl Part {
    /// The activity log and the settings no feature section holds are an admin's to see.
    fn is_admin_only(self) -> bool {
        matches!(
            self,
            Self::Activity
                | Self::General
                | Self::SignIn
                | Self::Http
                | Self::Storage
                | Self::Logging
                | Self::Worker
        )
    }

    fn content(self) -> Element {
        match self {
            Self::People => rsx! { People {} },
            Self::Mcp => rsx! { crate::mcp::Mcp {} },
            Self::Assistant => rsx! { crate::features::Assistant {} },
            Self::Reference => rsx! { crate::features::Reference {} },
            Self::Mail => rsx! { crate::features::Mail {} },
            Self::MailAnalysis => rsx! { crate::features::MailAnalysis {} },
            Self::Proposals => rsx! { crate::features::Proposals {} },
            Self::Recurring => rsx! { crate::features::Recurring {} },
            Self::Formatting => rsx! { crate::formatting::Formatting {} },
            Self::Banks => rsx! { Banks {} },
            Self::Keys => rsx! { ApiKeys {} },
            Self::Categorization => rsx! { Categorization {} },
            Self::Server => rsx! { Server {} },
            Self::ServerStatus => rsx! { ServerStatus {} },
            Self::ServerJobs => rsx! { ServerJobs {} },
            Self::General => rsx! { PlainSection { title: "General", group: Group::General } },
            Self::SignIn => rsx! { PlainSection { title: "Sign-in", group: Group::SignIn } },
            Self::Http => rsx! { PlainSection { title: "HTTP", group: Group::Http } },
            Self::Storage => {
                rsx! { PlainSection { title: "Storage and backups", group: Group::Storage } }
            }
            Self::Logging => {
                rsx! { PlainSection { title: "Logging and tracing", group: Group::Logging } }
            }
            Self::Worker => {
                rsx! { PlainSection { title: "Worker and cleanup", group: Group::Worker } }
            }
            Self::Activity => rsx! { Activity {} },
            Self::About => rsx! { About {} },
        }
    }
}

/// Each section loads independently. Its anchor exists during loading and on error.
#[component]
pub fn SettingsPage(section: String) -> Element {
    let api = use_api();
    let admin = api.is_admin();
    let budget = match api.session() {
        SessionState::SignedIn(session) => {
            session.budget.map(|budget| budget.id).unwrap_or_default()
        }
        _ => String::new(),
    };
    let parts = PARTS
        .into_iter()
        .filter(|(part, _, _)| admin || !part.is_admin_only());
    use_config_provider();
    rsx! {
        div { class: "page settings",
            nav { class: "settings-index", aria_label: "Settings sections",
                for (_, id, title) in parts.clone() {
                    a { key: "{id}", href: "#{id}",
                        aria_current: (section == id || (section.is_empty() && id == "people")).then_some("location"),
                        "{title}"
                    }
                }
            }
            div { class: "settings-parts",
                for (part, id, title) in parts {
                    div { key: "{budget}:{id}", id, class: "settings-part", tabindex: "-1", role: "group", aria_label: "{title}",
                        onmounted: {
                            let is_target = section == id;
                            move |event| async move {
                                // The initial fragment can arrive before the app mounts its target.
                                if is_target {
                                    let element = event.data();
                                    let _ = element.set_focus(true).await;
                                    let _ = element.scroll_to_with_options(ScrollToOptions {
                                        behavior: ScrollBehavior::Instant,
                                        vertical: ScrollLogicalPosition::Start,
                                        horizontal: ScrollLogicalPosition::Nearest,
                                    }).await;
                                }
                            }
                        },
                        {part.content()}
                    }
                }
            }
        }
    }
}
