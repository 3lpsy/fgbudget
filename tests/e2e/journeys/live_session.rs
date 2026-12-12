//! The session cookie on the real backend: a token handed over in the address signs the
//! browser in, not one tab. A category another client made opens in a second tab, signing
//! out in one tab signs out the other, and a link opened signed out lands on its page after
//! the sign-in. No token is left where a script could read it.
use fgbudget_e2e::{App, DESKTOP, Outcome, Page, Reader, ensure, same};
use serde_json::{Value, json};

const OWNER: &str = "ada";
const CATEGORY: &str = "Kayak fund";
const GATE: &str = "document.querySelector('main.gate') && !document.querySelector('.app')";

/// The category's own page, signed in, as an expression.
fn category_page() -> String {
    format!(
        "document.querySelector('.app') && document.querySelector('.cattl')?.textContent.includes({})",
        json!(CATEGORY)
    )
}

/// Nothing a script can reach holds the token: the address, either storage or the cookies
/// it may read. The session cookie is `HttpOnly`, so `document.cookie` does not list it.
async fn no_token_rests(page: &Page, token: &str, label: &str) -> Outcome {
    let script = format!(
        "(() => {{ const token = {}; const kept = [sessionStorage, localStorage].flatMap(area => Object.keys(area).map(key => area.getItem(key))); return {{ address: location.href.includes(token), stored: kept.some(value => value.includes(token)), legacy: sessionStorage.getItem('fgbudget.token'), cookie: document.cookie.includes(token) || document.cookie.includes('fgbudget_session') }}; }})()",
        json!(token)
    );
    let found = page.evaluate(&script).await?;
    let clean = json!({ "address": false, "stored": false, "legacy": null, "cookie": false });
    same(found, clean, &format!("{label}: where the token rests"))
}

/// Delay only the session body after the first budget is saved. Accelerate its deadline
/// so CI exercises the abort and Retry paths without waiting for a real network timeout.
async fn stall_first_budget_refresh(page: &Page) -> Outcome {
    page.evaluate(r#"
        (() => {
            const fetch = window.fetch.bind(window);
            const timer = window.setTimeout.bind(window);
            let saved = false;
            window.fetch = async (request, ...options) => {
                const path = new URL(request.url || request, location.href).pathname;
                if (saved && path === "/api/v1/session") {
                    window.fetch = fetch;
                    window.setTimeout = timer;
                    const signal = request.signal;
                    return new Response(new ReadableStream({ start(stream) {
                        const fail = () => stream.error(new DOMException("Timed out", "AbortError"));
                        if (signal.aborted) fail();
                        else signal.addEventListener("abort", fail, {once: true});
                    }}));
                }
                const response = await fetch(request, ...options);
                if (path === "/api/v1/budgets" && request.method === "POST" && response.ok) {
                    saved = true;
                    window.setTimeout = (fn, ms, ...args) => timer(fn, ms === 75000 ? 50 : ms, ...args);
                }
                return response;
            };
        })()
    "#).await?;
    Ok(())
}

/// Signs the owner in with a token in the address and names the first budget.
async fn signed_in_by_token(app: &App, token: &str) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={token}"),
        "document.querySelector('main.gate #first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Home").await?;
    stall_first_budget_refresh(page).await?;
    page.press("Create budget").await?;
    page.see("Cannot reach fgbudget").await?;
    ensure(
        page.evaluate("!document.querySelector('#first-budget, .app')")
            .await?
            == true,
        "old budget controls stayed active during a failed switch",
    )?;
    page.press("Try again").await?;
    page.wait("document.querySelector('.app #to-budget')", "the month")
        .await?;
    no_token_rests(page, token, "after the first sign-in").await
}

/// Another client makes a category in the budget's first expense group: the path of its page.
async fn category_from_another_client(reader: &Reader) -> Outcome<String> {
    let groups = reader.get("/category-groups").await?;
    let groups = groups.as_array().cloned().unwrap_or_default();
    let group = groups.iter().find(|group| group["is_income"] != true);
    let group = group.ok_or("the new budget has no expense group")?;
    let data = json!({ "group_id": group["id"], "name": CATEGORY });
    let made: Value = reader.post("/categories", data).await?;
    let id = made["id"].as_str().ok_or("the new category has no id")?;
    Ok(format!("/categories/{id}"))
}

/// The bug this journey is for: a link opened in a new tab showed the sign-in page.
async fn a_new_tab_is_signed_in(app: &App, path: &str, token: &str) -> Outcome<Page> {
    let second = app.new_tab().await?;
    second.load(path, &category_page()).await?;
    same(
        second.text("location.pathname").await?,
        path.to_owned(),
        "the second tab's page",
    )?;
    no_token_rests(&second, token, "in the second tab").await?;
    Ok(second)
}

// Settings requests grants after its policy arrives. Finish that authenticated read before revoking the cookie.
async fn sign_out(app: &App) -> Outcome {
    app.open("/settings").await?;
    app.page().see("No active grants.").await?;
    app.page().press("Sign out").await
}

/// Signing out in the first tab leaves the second, which shares its cookie, at the gate too.
/// The second stays in the background: coming back to it would ask the server, and it is
/// the word from the first tab that must sign it out.
async fn signing_out_reaches_the_other_tab(app: &App, second: &Page) -> Outcome {
    let page = app.page();
    page.cdp("Page.bringToFront", json!({})).await?;
    sign_out(app).await?;
    page.wait(GATE, "the sign-in gate in the first tab").await?;
    page.see("You are signed out.").await?;
    second
        .wait(GATE, "the sign-in gate in the second tab")
        .await?;
    second.see("You are signed out.").await?;
    ensure(
        !second
            .evaluate("localStorage.getItem('fgbudget.signed-out')")
            .await?
            .is_null(),
        "the sign-out was not told to the other tabs",
    )
}

/// A link opened signed out shows the gate and keeps its address.
async fn cold_load_signed_out(app: &App, path: &str) -> Outcome {
    let page = app.page();
    // The page asks who is signed in, and nobody is: the one refusal this journey provokes.
    app.expect_refusal("/session", 401);
    page.load(path, GATE).await?;
    page.see("Sign in").await?;
    same(
        page.text("location.pathname").await?,
        path.to_owned(),
        "the address under the gate",
    )
}

/// Leaves the document, so the next load is a fresh one even to the address it was at.
async fn leave(page: &Page) -> Outcome {
    page.cdp("Page.navigate", json!({ "url": "about:blank" }))
        .await?;
    page.wait("location.href === 'about:blank'", "the blank page")
        .await
}

/// The same link with a token: the category's page, and the token gone from everywhere.
async fn deep_link_with_a_token(app: &App, path: &str) -> Outcome {
    let page = app.page();
    cold_load_signed_out(app, path).await?;
    let token = app.dev_token(OWNER, true)?;
    leave(page).await?;
    page.load(&format!("{path}#token={token}"), &category_page())
        .await?;
    same(
        page.text("location.pathname + location.search + location.hash")
            .await?,
        path.to_owned(),
        "the address after the sign-in",
    )?;
    no_token_rests(page, &token, "after the deep link").await
}

/// The provider's way back: the callback address with the token, and the page the sign-in
/// left from and when noted beforehand. A development server has no provider, so the notes
/// the Sign in button would leave are written here; without them the callback signs nobody in.
async fn sign_in_returns_to_the_page_it_left(app: &App, path: &str) -> Outcome {
    let page = app.page();
    sign_out(app).await?;
    page.wait(GATE, "the sign-in gate").await?;
    cold_load_signed_out(app, path).await?;
    let note = format!(
        "sessionStorage.setItem('fgbudget.after-sign-in', {}); \
         sessionStorage.setItem('fgbudget.sign-in-start', String(Date.now()))",
        json!(path)
    );
    page.evaluate(&note).await?;
    let token = app.dev_token(OWNER, true)?;
    page.load(&format!("/openid-cb?token={token}"), &category_page())
        .await?;
    same(
        page.text("location.pathname + location.search + location.hash")
            .await?,
        path.to_owned(),
        "the address after the callback",
    )?;
    ensure(
        page.evaluate("sessionStorage.getItem('fgbudget.after-sign-in')")
            .await?
            .is_null(),
        "the page to come back to is still noted after the return",
    )?;
    no_token_rests(page, &token, "after the callback").await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn live_session_cookie_signs_in_every_tab_and_returns_to_a_deep_link() {
    let Some((app, reader, token)) = App::start_live(DESKTOP).await else {
        return;
    };
    let outcome = async {
        signed_in_by_token(&app, &token).await?;
        let path = category_from_another_client(&reader).await?;
        let second = a_new_tab_is_signed_in(&app, &path, &token).await?;
        signing_out_reaches_the_other_tab(&app, &second).await?;
        deep_link_with_a_token(&app, &path).await?;
        sign_in_returns_to_the_page_it_left(&app, &path).await
    }
    .await;
    app.finish(outcome).await;
}
