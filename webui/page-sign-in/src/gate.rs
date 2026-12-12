use dioxus::prelude::*;
use fgbudget_webui_component_icons::{Brand, Glyph, Icon, IconSize};
use fgbudget_webui_component_kit::Button;
use fgbudget_webui_provider_backend::use_api;

use crate::leave::go_to;

/// Signed out: the name and one button, which asks the server where to sign in and goes there.
#[component]
pub fn SignInGate() -> Element {
    let api = use_api();
    let mut is_busy = use_signal(|| false);
    let mut problem = use_signal(String::new);
    let start = move |_| {
        let backend = api.backend();
        is_busy.set(true);
        problem.set(String::new());
        spawn(async move {
            match backend.start_sign_in().await {
                Ok(sign_in) if go_to(&sign_in.authorization_url) => {}
                Ok(_) => problem.set("Could not open the sign-in page".to_owned()),
                Err(error) => problem.set(error.to_string()),
            }
            is_busy.set(false);
        });
    };
    rsx! {
        main { class: "gate",
            Brand {}
            if api.is_ended() {
                p { id: "signed-out", role: "status", "You are signed out." }
            } else {
                p { "The household budget." }
            }
            Button { is_busy: is_busy(), onclick: start, "Sign in" }
            if !problem().is_empty() {
                p { class: "warn", role: "alert", "{problem}" }
            }
        }
    }
}

/// The moment before the server has said who is signed in.
#[component]
pub fn Checking() -> Element {
    rsx! {
        // The same mark the page shows before the app has loaded, so nothing moves between them.
        main { class: "gate boot", "aria-busy": "true", role: "status", "aria-label": "Loading",
            Brand {}
        }
    }
}

/// The server did not answer the session question. Nothing else can work, so say so and
/// offer to ask again.
#[component]
pub fn Unreachable(message: String) -> Element {
    let api = use_api();
    rsx! {
        main { class: "gate",
            Glyph { icon: Icon::Alert, size: IconSize::Huge }
            h1 { "Cannot reach fgbudget" }
            p { "{message}" }
            Button { onclick: move |_| api.check_session(), "Try again" }
        }
    }
}
