//! Everything the page got wrong out loud: uncaught exceptions, `console.error`, the browser's
//! own error log and Content-Security-Policy violations, across every document of the journey.
use std::sync::{Arc, Mutex};

use serde_json::Value;
use thirtyfour::cdp::RawEvent;
use tokio::sync::broadcast;
use tokio::task::JoinHandle;

/// An API refusal a journey provokes on purpose: Chrome logs every 4xx answer as an error.
struct Refusal {
    path_suffix: String,
    status: u16,
}

pub struct Console {
    errors: Arc<Mutex<Vec<String>>>,
    expected: Arc<Mutex<Vec<Refusal>>>,
    task: JoinHandle<()>,
}

fn is_expected(entry: &Value, expected: &[Refusal]) -> bool {
    let (url, text) = (entry["url"].as_str(), entry["text"].as_str());
    entry["source"] == "network"
        && expected.iter().any(|refusal| {
            url.is_some_and(|url| {
                // The budget a request names rides in its query; the path is what was refused.
                let path = url.split_once('?').map_or(url, |(path, _)| path);
                url.ends_with(&refusal.path_suffix) || path.ends_with(&refusal.path_suffix)
            }) && text.is_some_and(|text| text.contains(&format!("status of {}", refusal.status)))
        })
}

/// The error an event stands for, if it is one.
fn error_of(event: &RawEvent, expected: &[Refusal]) -> Option<String> {
    let params = &event.params;
    match event.method.as_str() {
        "Runtime.exceptionThrown" => {
            let details = &params["exceptionDetails"];
            let text = details["exception"]["description"]
                .as_str()
                .or(details["text"].as_str())
                .unwrap_or("uncaught exception");
            Some(format!("exception: {text}"))
        }
        "Runtime.consoleAPICalled" if params["type"] == "error" || params["type"] == "assert" => {
            let args = params["args"].as_array().into_iter().flatten();
            let parts: Vec<String> = args
                .map(|arg| match arg.get("value") {
                    Some(Value::String(text)) => text.clone(),
                    Some(value) => value.to_string(),
                    None => arg["description"].as_str().unwrap_or("?").to_owned(),
                })
                .collect();
            Some(format!("console.error: {}", parts.join(" ")))
        }
        "Log.entryAdded" => {
            let entry = &params["entry"];
            (entry["level"] == "error" && !is_expected(entry, expected)).then(|| {
                format!(
                    "{} log: {} {}",
                    entry["source"].as_str().unwrap_or("browser"),
                    entry["text"].as_str().unwrap_or_default(),
                    entry["url"].as_str().unwrap_or_default()
                )
            })
        }
        "Audits.issueAdded" if params["issue"]["code"] == "ContentSecurityPolicyIssue" => {
            let details = &params["issue"]["details"]["contentSecurityPolicyIssueDetails"];
            Some(format!(
                "CSP violation: {} blocked {}",
                details["violatedDirective"].as_str().unwrap_or("?"),
                details["blockedURL"].as_str().unwrap_or("inline or eval")
            ))
        }
        _ => None,
    }
}

impl Console {
    pub fn watch(mut events: broadcast::Receiver<RawEvent>) -> Self {
        let errors = Arc::new(Mutex::new(Vec::new()));
        let expected = Arc::new(Mutex::new(Vec::new()));
        let (shared, refusals) = (errors.clone(), expected.clone());
        let task = tokio::spawn(async move {
            loop {
                let error = match events.recv().await {
                    Ok(event) => error_of(&event, &refusals.lock().unwrap()),
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        Some("the console watch lost browser events".to_owned())
                    }
                    Err(broadcast::error::RecvError::Closed) => return,
                };
                shared.lock().unwrap().extend(error);
            }
        });
        Self {
            errors,
            expected,
            task,
        }
    }

    /// Declares, before provoking it, a refusal of a request whose URL ends with `path_suffix`.
    pub fn expect_refusal(&self, path_suffix: &str, status: u16) {
        self.expected.lock().unwrap().push(Refusal {
            path_suffix: path_suffix.to_owned(),
            status,
        });
    }

    /// Fails when any page of the journey logged an error or violated the policy.
    pub fn verdict(self) -> Result<(), String> {
        self.task.abort();
        match self.errors.lock().unwrap().as_slice() {
            [] => Ok(()),
            errors => Err(format!("the browser console has errors: {errors:#?}")),
        }
    }
}
