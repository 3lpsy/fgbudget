//! One page over CDP, with the journey vocabulary: load, wait, press, click and edit.
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use thirtyfour::cdp::{Cdp, CdpSession};

use crate::Outcome;

const POLL: Duration = Duration::from_millis(50);
const WAIT: Duration = Duration::from_secs(30);
/// A fresh document compiles the whole UI bundle, which a loaded machine can stall far longer
/// than one step.
const BOOT: Duration = Duration::from_secs(90);

/// How a page is reached: the journey's own tab over the CDP socket, or a tab opened later
/// through the WebDriver, which speaks to the tab it last switched to.
enum Wire {
    Socket(CdpSession),
    Driver(Cdp),
}

pub struct Page {
    wire: Wire,
    base: String,
}

impl Page {
    pub(super) async fn new(cdp: CdpSession, base: &str) -> Outcome<Self> {
        let page = Self {
            wire: Wire::Socket(cdp),
            base: base.trim_end_matches('/').to_owned(),
        };
        // Log and Audits feed the console watch: the browser's own errors and policy violations.
        for method in [
            "Page.enable",
            "Runtime.enable",
            "Log.enable",
            "Audits.enable",
        ] {
            page.cdp(method, json!({})).await?;
        }
        Ok(page)
    }

    /// The tab the WebDriver is on, at the same server as `first`. Nothing is enabled on it:
    /// the console watch and the loopback guard listen to the first tab only.
    pub(super) fn in_driver_tab(cdp: Cdp, first: &Page) -> Self {
        Self {
            wire: Wire::Driver(cdp),
            base: first.base.clone(),
        }
    }

    pub async fn cdp(&self, method: &str, params: Value) -> Outcome<Value> {
        let sent = match &self.wire {
            Wire::Socket(cdp) => cdp
                .send_raw(method, params)
                .await
                .map_err(|e| e.to_string()),
            Wire::Driver(cdp) => cdp
                .send_raw(method, params)
                .await
                .map_err(|e| e.to_string()),
        };
        sent.map_err(|e| format!("{method}: {e}"))
    }

    /// Evaluates an expression in the page, awaiting a promise, and returns its JSON value.
    pub async fn evaluate(&self, expression: &str) -> Outcome<Value> {
        let params =
            json!({ "expression": expression, "returnByValue": true, "awaitPromise": true });
        let reply = self.cdp("Runtime.evaluate", params).await?;
        if let Some(details) = reply.get("exceptionDetails") {
            let description = details["exception"]["description"].as_str();
            return Err(description
                .or(details["text"].as_str())
                .unwrap_or("evaluation failed")
                .to_owned());
        }
        Ok(reply["result"].get("value").cloned().unwrap_or(Value::Null))
    }

    pub async fn text(&self, expression: &str) -> Outcome<String> {
        let value = self.evaluate(expression).await?;
        value
            .as_str()
            .map(str::to_owned)
            .ok_or(format!("{expression} is not a string: {value}"))
    }

    /// Polls a truthy expression for up to 30 seconds. A timeout quotes what the page shows.
    pub async fn wait(&self, expression: &str, label: &str) -> Outcome {
        self.wait_for(expression, label, WAIT).await
    }

    /// As `wait`, for a step the server takes minutes over.
    pub async fn wait_up_to(&self, expression: &str, label: &str, limit: Duration) -> Outcome {
        self.wait_for(expression, label, limit).await
    }

    async fn wait_for(&self, expression: &str, label: &str, limit: Duration) -> Outcome {
        let deadline = Instant::now() + limit;
        loop {
            if is_truthy(&self.evaluate(expression).await?) {
                return Ok(());
            }
            if Instant::now() > deadline {
                let shown = self.text("document.body?.innerText || ''").await;
                return Err(format!(
                    "timed out: {label}\n--- page ---\n{}",
                    shown.unwrap_or_default()
                ));
            }
            tokio::time::sleep(POLL).await;
        }
    }

    /// Waits until the page shows `text` anywhere.
    pub async fn see(&self, text: &str) -> Outcome {
        let expression = format!("document.body?.innerText.includes({})", json!(text));
        self.wait(&expression, &format!("the page shows {text:?}"))
            .await
    }

    /// Loads `path` as a fresh document and waits for the app to render `ready`.
    pub async fn load(&self, path: &str, ready: &str) -> Outcome {
        let origin = self.evaluate("performance.timeOrigin").await?;
        let url = format!("{}{path}", self.base);
        self.cdp("Page.navigate", json!({ "url": url })).await?;
        let ready = format!("performance.timeOrigin !== {origin} && !!({ready})");
        self.wait_for(&ready, &format!("{path} renders"), BOOT)
            .await
    }

    /// Clicks the first match once it exists.
    pub async fn click(&self, selector: &str) -> Outcome {
        let selector = json!(selector);
        let script = format!(
            "(() => {{ const e = document.querySelector({selector}); if (!e || e.disabled || e.getAttribute('aria-disabled') === 'true') return false; e.click(); return true; }})()"
        );
        self.wait(&script, &format!("click {selector}")).await
    }

    /// Clicks the visible, enabled link or button whose text or label is exactly `label`.
    pub async fn press(&self, label: &str) -> Outcome {
        let label = json!(label);
        let script = format!(
            "(() => {{ const b = [...document.querySelectorAll('a,button')].find(e => (e.textContent.trim() === {label} || e.getAttribute('aria-label') === {label}) && e.getBoundingClientRect().width && !e.disabled && e.getAttribute('aria-disabled') !== 'true'); if (!b) return false; b.click(); return true; }})()"
        );
        self.wait(&script, &format!("press {label}")).await
    }

    /// Focuses the visible, enabled button that says exactly `label`, without scrolling, and
    /// keeps it as `window.__focused` so a step can ask whether it still has the focus.
    pub async fn focus(&self, label: &str) -> Outcome {
        let label = json!(label);
        let script = format!(
            "(() => {{ const b = [...document.querySelectorAll('button')].find(e => e.textContent.trim() === {label} && e.getBoundingClientRect().width && !e.disabled && e.getAttribute('aria-disabled') !== 'true'); if (!b) return false; b.focus({{ preventScroll: true }}); window.__focused = b; return document.activeElement === b; }})()"
        );
        self.wait(&script, &format!("focus {label}")).await
    }

    /// Presses Enter where the focus is, as a keyboard does: a focused button is clicked.
    pub async fn press_enter(&self) -> Outcome {
        for (kind, text) in [("keyDown", "\r"), ("keyUp", "")] {
            let key = json!({ "type": kind, "key": "Enter", "code": "Enter",
                "windowsVirtualKeyCode": 13, "text": text });
            self.cdp("Input.dispatchKeyEvent", key).await?;
        }
        Ok(())
    }

    /// Sets a field's value and dispatches `input` as typing would, once the field exists.
    pub async fn edit(&self, selector: &str, value: &str) -> Outcome {
        let (selector, value) = (json!(selector), json!(value));
        let script = format!(
            "(() => {{ const e = document.querySelector({selector}); if (!e) return false; e.value = {value}; e.dispatchEvent(new Event('input', {{ bubbles: true }})); return true; }})()"
        );
        self.wait(&script, &format!("edit {selector}")).await
    }

    /// Picks a select's option and dispatches `change` as a pick would, once the option exists.
    pub async fn choose(&self, selector: &str, value: &str) -> Outcome {
        let (selector, value) = (json!(selector), json!(value));
        let script = format!(
            "(() => {{ const e = document.querySelector({selector}); if (!e || e.disabled || ![...e.options].some(o => o.value === {value})) return false; e.value = {value}; e.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()"
        );
        self.wait(&script, &format!("choose {value} in {selector}"))
            .await
    }

    pub async fn viewport(&self, width: u32, height: u32) -> Outcome {
        let params = json!({ "width": width, "height": height, "deviceScaleFactor": 1, "mobile": width < 700 });
        self.cdp("Emulation.setDeviceMetricsOverride", params)
            .await
            .map(drop)
    }

    /// Saves a PNG under FGBUDGET_E2E_OUTPUT when a local run asks for evidence.
    pub async fn screenshot(&self, name: &str) -> Outcome {
        use base64::Engine;
        let Some(directory) = std::env::var_os("FGBUDGET_E2E_OUTPUT") else {
            return Ok(());
        };
        let shot = self
            .cdp("Page.captureScreenshot", json!({ "format": "png" }))
            .await?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(shot["data"].as_str().unwrap_or_default())
            .map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let file = std::path::Path::new(&directory).join(format!("{name}.png"));
        std::fs::write(file, bytes).map_err(|e| e.to_string())
    }
}

fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}
