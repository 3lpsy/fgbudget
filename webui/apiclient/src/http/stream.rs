use std::rc::Rc;

use fgbudget_webui_model::{Turn, TurnUpdate};
use gloo_net::http::RequestBuilder;
use js_sys::{Reflect, Uint8Array};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{ReadableStreamDefaultReader, RequestCredentials};

use crate::{ApiRequest, ApiResponse};

pub(super) async fn read(
    request: ApiRequest,
    update: Rc<dyn Fn(TurnUpdate)>,
) -> Result<ApiResponse, String> {
    let failed = || "The Assistant stream was interrupted".to_owned();
    let mut deadline = super::deadline::Deadline::new(request.is_long)?;
    let mut req = RequestBuilder::new(&request.path)
        .method(gloo_net::http::Method::POST)
        .credentials(RequestCredentials::SameOrigin)
        .abort_signal(Some(&deadline.signal()))
        .header("x-fgbudget-request", "1")
        .header("content-type", "application/json")
        .header("accept", "application/x-ndjson");
    if let Some(token) = request.token {
        req = req.header("authorization", &format!("Bearer {token}"));
    }
    let res = req
        .body(request.body.ok_or_else(failed)?)
        .map_err(|_| failed())?
        .send()
        .await
        .map_err(|_| failed())?;
    let status = res.status();
    if !(200..300).contains(&status) {
        return Ok(ApiResponse {
            status,
            body: res.text().await.map_err(|_| failed())?,
        });
    }
    let reader = res
        .body()
        .ok_or_else(failed)?
        .get_reader()
        .dyn_into::<ReadableStreamDefaultReader>()
        .map_err(|_| failed())?;
    let mut line = Vec::new();
    loop {
        let chunk = JsFuture::from(reader.read()).await.map_err(|_| failed())?;
        let done = Reflect::get(&chunk, &JsValue::from_str("done")).map_err(|_| failed())?;
        if done.as_bool() == Some(true) {
            return Err(failed());
        }
        let value = Reflect::get(&chunk, &JsValue::from_str("value")).map_err(|_| failed())?;
        let bytes = Uint8Array::new(&value).to_vec();
        if !bytes.is_empty() {
            deadline.restart();
        }
        for part in bytes.split_inclusive(|&b| b == b'\n') {
            line.extend_from_slice(part);
            if line.len() > 2 * 1024 * 1024 {
                return Err(failed());
            }
            if !line.ends_with(b"\n") {
                continue;
            }
            let event: Record = serde_json::from_slice(&line).map_err(|_| failed())?;
            line.clear();
            match event {
                Record::Started { conversation } => update(TurnUpdate::Started(conversation)),
                Record::Text { text } => update(TurnUpdate::Text(text)),
                Record::Step { message } => update(TurnUpdate::Step(message)),
                Record::Done { turn } => {
                    return Ok(ApiResponse {
                        status,
                        body: serde_json::json!({"data":turn}).to_string(),
                    });
                }
                Record::Error => return Err(failed()),
            }
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
enum Record {
    Started {
        conversation: String,
    },
    Text {
        text: String,
    },
    Step {
        message: fgbudget_webui_model::AssistantMessage,
    },
    Done {
        turn: Turn,
    },
    Error,
}
