use dioxus::prelude::*;
use fgbudget_webui_component_budgets::BudgetSwitcher;
use fgbudget_webui_component_icons::{Glyph, Icon, IconSize};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_provider_backend::{SessionState, use_api};
use fgbudget_webui_sitemap::{Offered, Place};

fn icon(place: Place) -> Icon {
    match place {
        Place::Recurring => Icon::Calendar,
        Place::Mail => Icon::Mail,
        Place::Reference => Icon::Book,
        Place::Assistant => Icon::Spark,
        Place::Categories => Icon::Tag,
        Place::Reports => Icon::Chart,
        Place::Rules => Icon::Bolt,
        Place::Payees => Icon::Users,
        Place::Notifications => Icon::Bell,
        Place::Logs => Icon::Terminal,
        _ => Icon::Sliders,
    }
}

/// `/more`: the pages without a tab, with a count where one says something. The server's log
/// is listed for its admins only, recurring items, received mail and the assistant only while
/// they are on.
#[component]
pub fn MorePage() -> Element {
    let api = use_api();
    let rules = use_backend_resource(|backend| async move { backend.rules().await });
    let payees = use_backend_resource(|backend| async move { backend.payees().await });
    let notices = use_backend_resource(|backend| async move { backend.unread_notices().await });
    let about = use_backend_resource(|backend| async move { backend.about().await });
    let count = |place: Place| match place {
        Place::Rules => match rules.state() {
            ResourceState::Ready(rules) => rules.len().to_string(),
            _ => String::new(),
        },
        Place::Payees => match payees.state() {
            ResourceState::Ready(payees) => payees.len().to_string(),
            _ => String::new(),
        },
        Place::Notifications => match notices.state() {
            ResourceState::Ready(count) if count.unread > 0 => format!("{} unread", count.unread),
            _ => String::new(),
        },
        _ => String::new(),
    };
    let who = match api.session() {
        SessionState::SignedIn(session) => format!("Signed in as {}", session.user.display_name),
        _ => String::new(),
    };
    let offered = match about.state() {
        ResourceState::Ready(found) => Offered {
            recurring: found.features.recurring,
            mail: found.features.mail,
            reference: found.features.reference,
            assistant: found.features.assistant,
        },
        _ => Offered::default(),
    };
    let admin = api.is_admin().then_some(Place::ADMIN);
    let places: Vec<Place> = Place::MORE
        .into_iter()
        .filter(|place| place.is_listed(offered))
        .chain(admin.into_iter().flatten())
        .collect();
    rsx! {
        BudgetSwitcher {}
        nav { class: "more one", "aria-label": "More",
            for place in places {
                Link { key: "{place.label()}", to: place.path(),
                    Glyph { icon: icon(place) }
                    "{place.label()}"
                    span { class: "n",
                        "{count(place)} "
                        Glyph { icon: Icon::Right, size: IconSize::Small }
                    }
                }
            }
        }
        p { class: "body dim", "{who}" }
    }
}
