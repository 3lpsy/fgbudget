//! A dropped response must stop generation while preserving the person's words and completed tools.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use crate::support::{
    TestApp,
    api::{HOME, household},
    assistant::{calls, settings},
};
use async_trait::async_trait;
use axum::body::{Body, Bytes};
use axum::extract::connect_info::MockConnectInfo;
use axum::http::{Request, StatusCode};
use fgbudget_assistant::{ChatMessage, ChatRequest, Journal, Model, ModelError, Reply};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tower::ServiceExt;

struct Delayed;
#[async_trait]
impl Model for Delayed {
    async fn chat(&self, _: ChatRequest<'_>) -> Result<Reply, ModelError> {
        unreachable!("the client requested a stream")
    }
    async fn stream(
        &self,
        req: ChatRequest<'_>,
        journal: &dyn Journal,
    ) -> Result<Reply, ModelError> {
        if matches!(req.messages.last(), Some(ChatMessage::Tool { .. })) {
            journal.delta("Partial answer").await;
            std::future::pending().await
        } else {
            calls("list_accounts", json!({}))
        }
    }
}

#[tokio::test]
async fn disconnect_cancels_the_model_after_the_recorded_step_and_keeps_partial_text() {
    let mut app = TestApp::new().await;
    let token = household(&app).await;
    app.set_assistant(Arc::new(Delayed), settings());
    let router = fgbudget_router::router(app.state.clone())
        .layer(MockConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1234))));
    let request = Request::post(format!("/api/v1/assistant/conversations?budget={HOME}"))
        .header("authorization", format!("Bearer {token}"))
        .header("accept", "application/x-ndjson")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"data":{"text":"Summarize the accounts"}}).to_string(),
        ))
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let mut body = response.into_body().into_data_stream();
    let mut next = async || {
        let bytes: Bytes = tokio::time::timeout(Duration::from_secs(5), body.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        serde_json::from_slice::<Value>(&bytes).unwrap()
    };
    let started = next().await;
    assert_eq!(started["event"], "started");
    let id = started["conversation"].as_str().unwrap();
    let step = next().await;
    assert_eq!(step["message"]["step"]["name"], "list_accounts");
    assert_eq!(
        next().await,
        json!({"event":"text","text":"Partial answer"})
    );
    drop(body);
    let path = format!("/assistant/conversations/{id}?budget={HOME}");
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let history = app.api_get(&path, &token).await;
            let messages = history["messages"].as_array().unwrap();
            if let Some(last) = messages.last().filter(|m| m["ended"] == "stopped") {
                assert_eq!(last["text"], "Partial answer");
                assert_eq!(messages.len(), 3);
                break;
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("generation should stop before the model timeout");
}
