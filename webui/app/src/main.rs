//! The fgbudget web UI: a single-page app the server embeds and serves at `/`.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod source;

use dioxus::prelude::*;
use fgbudget_webui_logging::use_rum;
use fgbudget_webui_provider_backend::BackendProvider;
use fgbudget_webui_routes::Route;

fn main() {
    // Only a browser runs the UI. The host build exists so workspace-wide checks cover it.
    #[cfg(target_arch = "wasm32")]
    {
        fgbudget_webui_logging::init();
        dioxus::launch(App);
    }
}

/// Starts browser monitoring when the server's runtime configuration asks for it. Draws nothing.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[component]
fn Monitoring() -> Element {
    use_rum();
    rsx! {}
}

/// The backend sits above the router, so the session and the shown month outlive any page.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[component]
fn App() -> Element {
    // Built before the router reads the address: a token in it is gone by then.
    let source = use_hook(source::backend);
    rsx! {
        BackendProvider { source,
            Monitoring {}
            Router::<Route> {}
        }
    }
}
