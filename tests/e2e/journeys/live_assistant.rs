//! A real browser reads two multi-frame answers from the candidate and a loopback model.
use std::convert::Infallible;
use std::sync::Arc;

use axum::{Router, body::Body, extract::State, routing::post};
use fgbudget_e2e::{App, DESKTOP, Outcome, Reader, Server, real_ui_dir, same, server_binary, skip};
use futures_util::{StreamExt, stream};
use serde_json::json;
use tokio::{net::TcpListener, sync::Notify};

type Chunk = Result<&'static str, Infallible>;

/// The test releases the terminal frame only after the browser renders the first fragment.
async fn reply(State(finish): State<Arc<Notify>>) -> ([(&'static str, &'static str); 1], Body) {
    let first = stream::once(async {
        Chunk::Ok("data: {\"choices\":[{\"delta\":{\"content\":\"A partial\"}}]}\n\n")
    });
    let last = stream::once(async move {
        finish.notified().await;
        Chunk::Ok(
            "data: {\"choices\":[{\"delta\":{\"content\":\" answer.\"},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n",
        )
    });
    (
        [("content-type", "text/event-stream")],
        Body::from_stream(first.chain(last)),
    )
}

async fn turns(app: &App, reader: &Reader, session: &str, finish: &Notify) -> Outcome {
    let page = app.page();
    page.load(
        &format!("/#token={session}"),
        "document.querySelector('#first-budget')",
    )
    .await?;
    page.edit("#first-budget", "Fixture").await?;
    page.press("Create budget").await?;
    page.click(".top button[aria-label='Assistant']").await?;
    for (i, question) in ["Hello", "One more question"].into_iter().enumerate() {
        page.edit("#chat-message", question).await?;
        page.press("Send").await?;
        page.wait(
            "document.querySelector('.chat-thread .chat-msg:not([data-role]) .chat-text')?.textContent === 'A partial' && document.querySelector('.chat-wait') && [...document.querySelectorAll('.chat-compose button')].some(b => b.textContent === 'Stop')",
            "first answer fragment and Stop",
        ).await?;
        finish.notify_one();
        page.wait(
            &format!("document.querySelectorAll('.chat-msg[data-role=assistant]').length === {} && [...document.querySelectorAll('.chat-msg[data-role=assistant] .chat-text')].at(-1)?.textContent === 'A partial answer.' && !document.querySelector('.chat-wait') && [...document.querySelectorAll('.chat-compose button')].some(b => b.textContent === 'Send')", i + 1),
            "completed answer and restored composer",
        ).await?;
    }
    let page = reader.get("/assistant/conversations/page").await?;
    let id = page["items"][0]["id"]
        .as_str()
        .ok_or("missing conversation")?;
    let conversation = reader
        .get(&format!("/assistant/conversations/{id}"))
        .await?;
    let messages = conversation["messages"]
        .as_array()
        .ok_or("missing messages")?;
    same(messages.len(), 4, "two stored turns")?;
    same(
        &messages[3]["text"],
        &json!("A partial answer."),
        "stored final answer",
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn streamed_turns_finish_in_the_open_drawer() {
    let Some(binary) = server_binary() else {
        skip("no candidate server");
        return;
    };
    let finish = Arc::new(Notify::new());
    let model = Router::new()
        .route("/v1/chat/completions", post(reply))
        .with_state(finish.clone());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let serving = tokio::spawn(async move { axum::serve(listener, model).await.unwrap() });
    let config = format!(
        "dev_mode = true\n[assistant]\nenabled = true\nbase_url = \"http://{address}\"\nmodel = \"fixture\"\n"
    );
    let server = Server::start_with(&binary, real_ui_dir().as_deref(), &config)
        .await
        .unwrap();
    let session = server.dev_token("ada", true).unwrap();
    let reader = Reader::new(&server.base, server.dev_token("ada", false).unwrap());
    if let Some(app) = App::over(&server.base, DESKTOP).await {
        let result = turns(&app, &reader, &session, &finish).await;
        app.finish(result).await;
    }
    serving.abort();
}
