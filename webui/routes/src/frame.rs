use dioxus::prelude::*;
use fgbudget_webui_component_shell::Shell;
use fgbudget_webui_component_transactions::{EditorProvider, use_editor};
use fgbudget_webui_hook_resource::{ResourceState, use_backend_resource};
use fgbudget_webui_model::{Locale, Views};
use fgbudget_webui_page_sign_in::{Checking, FirstBudget, SignInGate, Unreachable};
use fgbudget_webui_provider_backend::{SessionState, use_api};

use crate::route::Route;

/// The layout of every route: nothing of the budget shows until the server knows who is here.
#[component]
pub(crate) fn Frame() -> Element {
    match use_api().session() {
        SessionState::Checking => rsx! {
            Checking {}
        },
        SessionState::SignedOut => rsx! {
            SignInGate {}
        },
        SessionState::Unreachable(message) => rsx! {
            Unreachable { message }
        },
        SessionState::SignedIn(session) if session.budget.is_none() => rsx! {
            FirstBudget { user_name: session.user.display_name }
        },
        SessionState::SignedIn(session) => {
            let budget = session
                .budget
                .as_ref()
                .map(|budget| budget.id.as_str())
                .unwrap_or_default();
            let key = format!("{}:{budget}", session.user.id);
            rsx! {
                for key in [key] {
                    Formatted { key: "{key}",
                        EditorProvider { Signed {} }
                    }
                }
            }
        }
    }
}

/// Draws the budget once the server says how its money and dates read, and draws it anew
/// when that changes: amounts and dates are written in the style set here.
#[component]
fn Formatted(children: Element) -> Element {
    let formats = use_backend_resource(|backend| async move {
        // The signed-in call goes first, so a sign-out pressed meanwhile never meets it.
        let locale = backend.locale().await?;
        Ok((locale, backend.about().await?.views))
    });
    let (locale, views) = match formats.state() {
        ResourceState::Ready(found) => found,
        ResourceState::Loading => {
            return rsx! {
                Checking {}
            };
        }
        // The pages say what failed; amounts read as an Actual client's defaults meanwhile.
        ResourceState::Failed(_) => (Locale::default(), Views::default()),
    };
    locale.make_current();
    let key = format!("{locale:?} {views:?}");
    rsx! {
        // A list of one, so a new key replaces the subtree instead of updating it.
        for key in [key] {
            Viewed { key: "{key}", views, children: children.clone() }
        }
    }
}

/// Hands the view bounds to every page below.
#[component]
fn Viewed(views: Views, children: Element) -> Element {
    use_context_provider(|| views);
    children
}

/// The shell around the page. It sits under the editor, so its add button opens the one
/// transaction sheet, in the account the page is about if it is about one.
#[component]
fn Signed() -> Element {
    let editor = use_editor();
    let route = use_route::<Route>();
    let account_id = route.account_id();
    rsx! {
        Shell {
            place: route.place(),
            title: route.title(),
            account_id: route.account_id(),
            onadd: move |()| editor.add(account_id.clone()),
            Outlet::<Route> {}
        }
    }
}
