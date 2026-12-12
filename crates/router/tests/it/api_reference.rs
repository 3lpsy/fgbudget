//! Reference data through the real router: the switched-off answers, who may write, a
//! document's cleaning, bounds and lifespan, and jobs that end in proposals with and without
//! the model. Every store, line and amount is invented.

use crate::support;
use crate::support::TestApp;
use crate::support::api::{HOME, household};
use crate::support::budget::{NODE_A, envelope, sync_request};
use crate::support::proposals::{account, category, entered, group, on, today};
use crate::support::reference::{
    CONTEXT, NO_DOCUMENT, PAGE, SUMMARY, document, job, jobs_of, pasted, ran, reference_on,
};
use axum::http::{Method, StatusCode};
use chrono::{Days, Utc};
use fgbudget_bridge_fixtures::FakeModel;
use fgbudget_reference_jobs::ReferenceSettings;
use serde_json::{Value, json};

const OFF: StatusCode = StatusCode::CONFLICT;
const BAD: StatusCode = StatusCode::BAD_REQUEST;

/// Every write of the feature, each with a body that passes validation.
fn writes() -> Vec<(Method, String, Option<Value>)> {
    let paste = json!({"title": "Orders", "source": "paste", "text": "x", "lifespan": "job"});
    let day = today();
    vec![
        (Method::POST, "/reference".to_owned(), Some(paste)),
        (
            Method::PATCH,
            document(NO_DOCUMENT),
            Some(json!({"title": "Renamed"})),
        ),
        (Method::DELETE, document(NO_DOCUMENT), None),
        (
            Method::POST,
            jobs_of(NO_DOCUMENT),
            Some(job(&day, false, json!([]))),
        ),
    ]
}

fn in_days(days: u64) -> String {
    let day = Utc::now().date_naive().checked_add_days(Days::new(days));
    day.unwrap().format("%Y-%m-%d").to_string()
}

fn id(value: &Value) -> String {
    value["document"]["id"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn reference_off_reads_answer_empty_and_everything_else_is_feature_disabled() {
    let app = TestApp::new().await;
    let token = household(&app).await;
    let summary = app.api_get(SUMMARY, &token).await;
    assert_eq!(
        (summary["enabled"].clone(), summary["active"].clone()),
        (json!(false), json!(0))
    );
    assert_eq!(
        app.api_get(PAGE, &token).await,
        json!({"items": [], "next": null})
    );
    for (method, path, data) in writes() {
        let code = app
            .api_refused(method.clone(), &path, &token, data, OFF)
            .await;
        assert_eq!(code, "feature-disabled", "{method} {path}");
    }
    let asked = json!({"payee": "Harbor Books", "amount": -1840, "date": today()});
    app.api_refused(Method::POST, CONTEXT, &token, Some(asked), OFF)
        .await;
    app.api_refused(Method::GET, &document(NO_DOCUMENT), &token, None, OFF)
        .await;
}

#[tokio::test]
async fn only_a_signed_in_person_changes_reference_data_and_a_key_still_reads() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    reference_on(&mut app, None, ReferenceSettings::default());
    let key = app.key(&token, false).await;
    for (method, path, data) in writes() {
        let code = app
            .api_refused(method.clone(), &path, &key, data, StatusCode::FORBIDDEN)
            .await;
        assert_eq!(code, "unauthorized", "{method} {path}");
    }
    let kept = pasted(&app, &token, "Orders", "2026-11-02 Atlas 18.40").await;
    let reader = app.key(&token, true).await;
    let shown = app.api_get(&document(&id(&kept)), &reader).await;
    assert_eq!(shown["text"], "2026-11-02 Atlas 18.40");
    let summary = app.api_get(SUMMARY, &reader).await;
    assert_eq!(
        (summary["enabled"].clone(), summary["active"].clone()),
        (json!(true), json!(1))
    );
    // The context test changes nothing, so a read-only key may ask it.
    let asked = json!({"payee": "Harbor Books", "amount": -1840, "date": today()});
    let context = app
        .api_ok(Method::POST, CONTEXT, &reader, Some(asked))
        .await;
    assert_eq!(context["passages"], json!([]));
}

#[tokio::test]
async fn a_document_is_cleaned_bounded_and_its_lifespan_sets_its_state() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    let settings = ReferenceSettings {
        max_documents: 4,
        max_document_chars: 200,
        ..ReferenceSettings::default()
    };
    reference_on(&mut app, None, settings);
    let messy = "  Line one\r\nLine\u{7} two\u{200B}\r\n\r\nLast  ";
    let kept = pasted(&app, &token, "  Spring orders ", messy).await;
    assert_eq!(kept["text"], "Line one\nLine two\n\nLast");
    let shown = &kept["document"];
    assert_eq!(
        (
            shown["title"].clone(),
            shown["lines"].clone(),
            shown["state"].clone()
        ),
        (json!("Spring orders"), json!(4), json!("active"))
    );
    assert_eq!(
        (kept["entries"].clone(), kept["passages"].clone()),
        (json!(0), json!(2))
    );

    let long =
        json!({"title": "Long", "source": "paste", "text": "x".repeat(201), "lifespan": "job"});
    app.api_refused(Method::POST, "/reference", &token, Some(long), BAD)
        .await;
    let bad_file = json!({"title": "Sheet", "source": "upload", "file_name": "orders.pdf", "text": "x", "lifespan": "job"});
    app.api_refused(Method::POST, "/reference", &token, Some(bad_file), BAD)
        .await;
    let past = json!({"title": "Old", "source": "paste", "text": "x", "lifespan": "until", "until": "2020-01-01"});
    app.api_refused(Method::POST, "/reference", &token, Some(past), BAD)
        .await;

    let upload = json!({
        "title": "Sheet", "source": "upload", "file_name": "orders.csv", "text": "a,b",
        "lifespan": "until", "until": in_days(1), "context_terms": [" Harbor ", "harbor"],
    });
    let soon = app.api_made("/reference", &token, upload).await;
    assert_eq!(
        (
            soon["document"]["state"].clone(),
            soon["document"]["context_terms"].clone()
        ),
        (json!("expiring"), json!(["harbor"]))
    );
    let forever = json!({"title": "Notes", "source": "paste", "text": "y", "lifespan": "forever"});
    app.api_made("/reference", &token, forever).await;
    let later = json!({"title": "Later", "source": "paste", "text": "z", "lifespan": "until", "until": in_days(30)});
    let later = app.api_made("/reference", &token, later).await;
    let full = json!({"title": "One more", "source": "paste", "text": "w", "lifespan": "job"});
    app.api_refused(Method::POST, "/reference", &token, Some(full), OFF)
        .await;

    let expiring = app.api_get(&format!("{PAGE}?state=expiring"), &token).await;
    assert_eq!(expiring["items"].as_array().unwrap().len(), 1);
    let found = app.api_get(&format!("{PAGE}?search=note"), &token).await;
    assert_eq!(found["items"][0]["title"], "Notes");
    let first = app.api_get(&format!("{PAGE}?size=3"), &token).await;
    let next = first["next"].as_str().unwrap();
    let rest = app
        .api_get(&format!("{PAGE}?size=3&after={next}"), &token)
        .await;
    assert_eq!(rest["items"][0]["title"], "Spring orders", "newest first");

    let patch = Some(json!({"lifespan": "forever", "context_terms": ["Corner"]}));
    let edited = app
        .api_ok(Method::PATCH, &document(&id(&later)), &token, patch)
        .await;
    assert_eq!(
        (
            edited["document"]["until"].clone(),
            edited["document"]["context_terms"].clone()
        ),
        (json!(null), json!(["corner"]))
    );
    let empty = Some(json!({}));
    app.api_refused(Method::PATCH, &document(&id(&later)), &token, empty, BAD)
        .await;
    app.api_ok(Method::DELETE, &document(&id(&later)), &token, None)
        .await;
    let gone = StatusCode::NOT_FOUND;
    app.api_refused(Method::GET, &document(&id(&later)), &token, None, gone)
        .await;
    app.api_refused(Method::DELETE, &document(&id(&later)), &token, None, gone)
        .await;
}

/// The household's two purchases today and an order history that names them.
async fn purchases(app: &TestApp, token: &str) -> (String, String, String) {
    let checking = account(app, token, "Checking").await;
    let books = entered(app, token, &checking, "Harbor Books", -1840).await;
    let hose = entered(app, token, &checking, "Corner Garden", -725).await;
    let day = today();
    let text = format!(
        "Order history\n{day}  Atlas hardcover  18.40\n{day}  Garden hose  7.25\n\n{day}  Gift card  50.00"
    );
    (books, hose, text)
}

#[tokio::test]
async fn a_job_ties_entries_files_proposals_by_category_and_ends_a_one_job_document() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    reference_on(&mut app, None, ReferenceSettings::default());
    let (_books, hose, text) = purchases(&app, &token).await;
    let home = group(&app, &token, "Home").await;
    let garden = category(&app, &token, &home, "Garden").await;
    let kept = pasted(&app, &token, "Orders", &text).await;
    assert_eq!(kept["entries"], 3);
    let rules = json!([{"contains": "hose", "category_id": garden}]);
    let day = today();
    // Jobs file proposals, so they wait for those to be on.
    let refused = app
        .api_refused(
            Method::POST,
            &jobs_of(&id(&kept)),
            &token,
            Some(job(&day, false, rules.clone())),
            OFF,
        )
        .await;
    assert_eq!(refused, "feature-disabled");
    app.set_proposals(on());
    let wide = json!({"from": "2025-01-01", "to": day, "rules": []});
    app.api_refused(Method::POST, &jobs_of(&id(&kept)), &token, Some(wide), BAD)
        .await;
    let unknown = json!([{"contains": "hose", "category_id": "no-such-category"}]);
    app.api_refused(
        Method::POST,
        &jobs_of(&id(&kept)),
        &token,
        Some(job(&day, false, unknown)),
        BAD,
    )
    .await;
    let model = app
        .api_refused(
            Method::POST,
            &jobs_of(&id(&kept)),
            &token,
            Some(job(&day, true, json!([]))),
            OFF,
        )
        .await;
    assert_eq!(model, "feature-disabled", "no model is configured");

    let finished = ran(&app, &token, &id(&kept), job(&day, false, rules.clone())).await;
    assert_eq!(finished["state"], "done", "{finished}");
    let counts = &finished["counts"];
    assert_eq!(
        (
            counts["in_scope"].clone(),
            counts["entries"].clone(),
            counts["tied"].clone()
        ),
        (json!(2), json!(3), json!(2))
    );
    assert_eq!(
        (
            counts["by_rule"].clone(),
            counts["proposed"].clone(),
            counts["unclear"].clone()
        ),
        (json!(1), json!(1), json!(0))
    );
    assert_eq!(finished["results"][0]["transaction_id"], hose.as_str());
    assert!(
        finished["results"][0]["entry"]
            .as_str()
            .unwrap()
            .contains("Garden hose")
    );
    let proposals = app.api_get("/proposals/page", &token).await;
    let proposal = &proposals["items"][0];
    assert_eq!(
        (proposal["origin"].clone(), proposal["origin_ref"].clone()),
        (json!("reference"), finished["id"].clone())
    );
    assert_eq!(finished["proposal_ids"][0], proposal["id"]);
    let row = support::proposals::row(&app, &token, &hose).await;
    assert_eq!(
        row["category_id"],
        json!(null),
        "nothing changes until approved"
    );

    let shown = app.api_get(&document(&id(&kept)), &token).await;
    assert_eq!(shown["document"]["state"], "done");
    assert_eq!(shown["jobs"][0]["id"], finished["id"]);
    let again = app
        .api_refused(
            Method::POST,
            &jobs_of(&id(&kept)),
            &token,
            Some(job(&day, false, rules)),
            OFF,
        )
        .await;
    assert_eq!(again, "conflict", "a done document is not used");
}

#[tokio::test]
async fn the_model_decides_from_a_tied_line_and_questions_carry_matching_passages() {
    let mut app = TestApp::new().await;
    app.set_proposals(on());
    let token = household(&app).await;
    let model = FakeModel::start().await;
    let worker = reference_on(&mut app, Some(&model), ReferenceSettings::default());
    let (books, hose, text) = purchases(&app, &token).await;
    let home = group(&app, &token, "Home").await;
    let reading = category(&app, &token, &home, "Books").await;
    let reply = json!({"category": reading, "confidence": 90, "reason": "A book"});
    model.reply("category_choice", reply);
    let notes = json!({
        "title": "Orders", "source": "paste", "text": text, "lifespan": "forever",
        "context_terms": ["harbor"],
    });
    let kept = app.api_made("/reference", &token, notes).await;
    let finished = ran(&app, &token, &id(&kept), job(&today(), true, json!([]))).await;
    let counts = &finished["counts"];
    assert_eq!(
        (counts["by_model"].clone(), counts["proposed"].clone()),
        (json!(2), json!(2)),
        "{finished}"
    );
    let decided = finished["results"].as_array().unwrap();
    assert!(decided.iter().all(|result| result["decided_by"] == "model"));
    assert_eq!(
        app.api_get("/proposals/page", &token).await["items"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        kept["document"]["state"], "active",
        "a kept document stays in use"
    );

    // The entry's own line goes to the model: a model that fails on it fails the question.
    model.fail_containing("Atlas hardcover", 500);
    let again = ran(&app, &token, &id(&kept), job(&today(), true, json!([]))).await;
    assert_eq!(again["counts"]["model_failed"], 1, "{again}");

    // A day no line names: only the passage that holds the amount shares anything.
    let asked = json!({"payee": "Harbor Books", "amount": -1840, "date": "2026-01-02"});
    let context = app.api_ok(Method::POST, CONTEXT, &token, Some(asked)).await;
    let passages = context["passages"].as_array().unwrap();
    assert_eq!(passages.len(), 1, "{context}");
    assert!(
        passages[0]["text"]
            .as_str()
            .unwrap()
            .contains("Atlas hardcover")
    );
    assert_eq!(passages[0]["title"], "Orders");
    let other = json!({"payee": "Pelican Grocery", "amount": -1840, "date": today()});
    let none = app.api_ok(Method::POST, CONTEXT, &token, Some(other)).await;
    assert_eq!(none["passages"], json!([]), "no term names the payee");

    // The inbox's own questions carry passages too: the one whose payee a term names fails
    // with the model, the other is answered.
    worker.inbox().maintain(HOME, Utc::now()).await.unwrap();
    let inbox = app.api_get("/inbox", &token).await;
    let items = inbox["items"].as_array().unwrap();
    let suggestion = |transaction: &str| {
        let item = items
            .iter()
            .find(|item| item["transaction"]["id"] == transaction);
        item.unwrap()["suggestion"].clone()
    };
    assert_eq!(suggestion(&books), json!(null), "{inbox}");
    assert_eq!(
        suggestion(&hose)["category_id"],
        reading.as_str(),
        "{inbox}"
    );
}

#[tokio::test]
async fn a_synced_date_format_changes_document_entries_and_matching_passages() {
    let mut app = TestApp::new().await;
    let token = app.sign_in(support::ada()).await;
    let (_, group) = app.uploaded(&token, HOME).await;
    reference_on(&mut app, None, ReferenceSettings::default());

    let data = json!({
        "title": "Orders", "source": "paste", "lifespan": "forever", "context_terms": ["harbor"],
        "text": "09.03.2026 Almanac 12.02\n\n03.09.2026 Atlas 10.11",
    });
    let kept = app.api_made("/reference", &token, data).await;
    assert_eq!(kept["entries"], 0);
    let stamp = format!(
        "{}-0000-{NODE_A}",
        Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ")
    );
    let pref = envelope(&stamp, "preferences", "dateFormat", "value", "S:dd.MM.yyyy");
    app.synced(&token, &sync_request(HOME, &group, vec![pref]))
        .await;
    let shown = app.api_get(&document(&id(&kept)), &token).await;
    assert_eq!(shown["entries"], 2);
    let question = json!({"payee": "Harbor", "amount": -999, "date": "2026-03-09"});
    let result = app
        .api(Method::POST, CONTEXT, Some(&token), Some(question))
        .await;
    let passages = result.json()["data"]["passages"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(passages.len(), 1);
    assert_eq!(passages[0]["text"], "09.03.2026 Almanac 12.02");
}

#[tokio::test]
async fn pdf_import_requires_opt_in_a_session_and_access_to_the_budget_before_reading() {
    use crate::support::three_users;
    let mut app = TestApp::new().await;
    let (_, owner, stranger) = three_users(&app).await;
    app.uploaded(&owner, HOME).await;
    let path = format!("/reference/pdf-text?budget={HOME}");
    let post = Method::POST;
    reference_on(&mut app, None, ReferenceSettings::default());
    assert_eq!(app.api_get(SUMMARY, &owner).await["max_pdf_bytes"], 0);
    app.api_refused(post.clone(), &path, &owner, None, OFF)
        .await;
    let settings = ReferenceSettings {
        pdf_enabled: true,
        ..ReferenceSettings::default()
    };
    reference_on(&mut app, None, settings);
    app.api_refused(post.clone(), &path, &stranger, None, StatusCode::NOT_FOUND)
        .await;
    for readonly in [true, false] {
        let key = app.key(&owner, readonly).await;
        app.api_refused(post.clone(), &path, &key, None, StatusCode::FORBIDDEN)
            .await;
    }
    if app.api_get(SUMMARY, &owner).await["max_pdf_bytes"]
        .as_u64()
        .unwrap()
        > 0
    {
        app.api_refused(post, &path, &owner, Some(json!({"text":"unparsed"})), BAD)
            .await;
    }
}
