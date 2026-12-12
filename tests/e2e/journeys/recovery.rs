//! The page can recover its startup message and its resource retry callbacks after failures.
use axum::{Router, http::StatusCode, routing::get};
use fgbudget_e2e::{App, DESKTOP, Outcome, Page, Viewport, real_ui_dir, same, skip};
use serde_json::{Value, json};
use tokio::net::TcpListener;

async fn listener_count(page: &Page) -> Outcome<Value> {
    let result = page
        .cdp(
            "Runtime.evaluate",
            json!({"expression":"(getEventListeners(document).visibilitychange || []).length",
               "includeCommandLineAPI":true, "returnByValue":true}),
        )
        .await?;
    Ok(result["result"]["value"].clone())
}

async fn retry_people(app: &App, session: &str) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={session}"),
        "document.querySelector('#first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Fixture").await?;
    page.press("Create budget").await?;
    page.wait(
        "document.querySelector('a[href=\"/settings\"]')",
        "settings link",
    )
    .await?;
    page.evaluate(r#"
        const realFetch = window.fetch;
        window.peopleAttempts = 0;
        window.peopleOffline = true;
        window.fetch = async function(request, ...args) {
            if (new URL(request.url || request, location.href).pathname === '/api/v1/members') {
                ++window.peopleAttempts;
                if (window.peopleOffline) {
                    return new Response('{"error":{"code":"unavailable","message":"Temporary refusal"}}',
                        {status: 503, headers: {'content-type':'application/json'}});
                }
            }
            return realFetch.call(this, request, ...args);
        };
    "#).await?;
    page.click("a[href='/settings']").await?;
    page.see("Try again").await?;
    let listeners = listener_count(page).await?;
    for _ in 0..2 {
        let before = page.evaluate("window.peopleAttempts").await?;
        // Focus and visibility can fire separately; let the focus debounce rearm before refreshing.
        page.evaluate("new Promise(resolve => setTimeout(() => {window.dispatchEvent(new Event('focus')); resolve()}, 100))").await?;
        page.wait(
            &format!("window.peopleAttempts > {before}"),
            "People refreshed",
        )
        .await?;
    }
    // The most recent refresh may already have returned while its event pair is still debouncing.
    page.evaluate("new Promise(resolve => setTimeout(resolve, 100))")
        .await?;
    page.evaluate("window.peopleOffline = false").await?;
    page.press("Try again").await?;
    page.wait(
        "[...document.querySelectorAll('section')].some(s => s.querySelector('h2')?.textContent === 'People' && s.querySelector('.rw') && !s.querySelector('[role=alert]'))",
        "people loaded after retry",
    ).await?;
    same(
        listener_count(page).await?,
        listeners,
        "focus leaves no extra visibility listener",
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn failed_settings_section_recovers_after_focus_and_retry() {
    let Some((app, _, session)) = App::start_live(DESKTOP).await else {
        return;
    };
    let outcome = retry_people(&app, &session).await;
    app.finish(outcome).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn missing_javascript_replaces_the_loading_screen() {
    let Some(ui) = real_ui_dir() else {
        skip("no production web bundle");
        return;
    };
    let index = std::fs::read_to_string(ui.join("index.html")).unwrap();
    let bootstrap = std::fs::read_to_string(ui.join("bootstrap.js")).unwrap();
    let css = std::fs::read_to_string(ui.join("assets/fg.css")).unwrap();
    let favicon = std::fs::read_to_string(ui.join("assets/favicon.svg")).unwrap();
    let mut server = Router::new();
    for (route, mime, source) in [
        ("/", "text/html", index),
        ("/bootstrap.js", "text/javascript", bootstrap),
        ("/assets/fg.css", "text/css", css),
        ("/assets/favicon.svg", "image/svg+xml", favicon),
    ] {
        server = server.route(
            route,
            get(move || {
                let body = source.clone();
                async move { ([("content-type", mime)], body) }
            }),
        );
    }
    let server = server.fallback(|| async { StatusCode::NOT_FOUND });
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let serving = tokio::spawn(async move { axum::serve(listener, server).await.unwrap() });
    if let Some(app) = App::over(&url, DESKTOP).await {
        app.expect_refusal("/fgbudget.js", 404);
        app.expect_refusal("/fgbudget_bg.wasm", 404);
        let result = app.page().load("/", "document.querySelector('#main')?.textContent.includes('Reload this page') && getComputedStyle(document.querySelector('.boot')).display === 'none'").await;
        app.finish(result).await;
    }
    serving.abort();
}

async fn click_through_sheet(app: &App) -> Outcome {
    let page = app.page();
    app.open("/").await?;
    page.click(".top button[aria-label='Assistant']").await?;
    page.edit("#chat-message", "Unsent note").await?;
    page.press("Add transaction").await?;
    page.wait(
        "document.querySelector('.sheet .hd .x')",
        "transaction sheet",
    )
    .await?;
    page.evaluate("Promise.all(document.querySelector('.sheet').getAnimations().map(animation => animation.finished))").await?;
    let center = page.evaluate(
        "const b = document.querySelector('.sheet .hd .x'); const r = b.getBoundingClientRect(); [r.x + r.width / 2, r.y + r.height / 2]",
    ).await?;
    for kind in ["mousePressed", "mouseReleased"] {
        page.cdp(
            "Input.dispatchMouseEvent",
            json!({
                "type": kind, "button": "left", "clickCount": 1, "x": center[0], "y": center[1]
            }),
        )
        .await?;
    }
    page.wait("!document.querySelector('.sheet') && document.querySelector('#chat-message')?.value === 'Unsent note'",
        "pointer dismissed the transaction sheet above the open Assistant").await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn modal_above_assistant_receives_pointer_clicks() {
    let viewport = Viewport {
        width: 1180,
        height: 800,
        ..DESKTOP
    };
    let Some(app) = App::start(viewport).await else {
        return;
    };
    let outcome = click_through_sheet(&app).await;
    app.finish(outcome).await;
}
