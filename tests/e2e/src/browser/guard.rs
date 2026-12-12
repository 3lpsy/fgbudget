//! Chrome's flags already send every non-loopback request to a dead proxy; the guard records
//! each one it attempted, so a journey that tried to leave the machine fails even when the page
//! swallowed the network error.
use std::sync::{Arc, Mutex};
use thirtyfour::cdp::RawEvent;
use tokio::{sync::broadcast, task::JoinHandle};

/// Hosts a request may reach; the browser is pointed at loopback fixtures only.
pub fn is_loopback(url: &str) -> bool {
    let Some((scheme, rest)) = url.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(host, port)| {
            if port.chars().all(|c| c.is_ascii_digit()) {
                host
            } else {
                authority
            }
        });
    ["http", "https", "ws", "wss"].contains(&scheme)
        && !authority.contains('@')
        && ["127.0.0.1", "localhost", "[::1]"].contains(&host)
}

/// A network request beyond loopback; data:, blob: and the browser's own chrome: pages never
/// reach the network.
fn is_forbidden(url: &str) -> bool {
    let network = ["http:", "https:", "ws:", "wss:", "ftp:"];
    network.iter().any(|scheme| url.starts_with(scheme)) && !is_loopback(url)
}

#[derive(Default)]
struct Record {
    blocked: Vec<String>,
    lost_events: bool,
}

pub struct Guard {
    record: Arc<Mutex<Record>>,
    task: JoinHandle<()>,
}

impl Guard {
    pub fn watch(mut events: broadcast::Receiver<RawEvent>) -> Self {
        let record = Arc::new(Mutex::new(Record::default()));
        let shared = record.clone();
        let task = tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(event) if event.method == "Network.requestWillBeSent" => {
                        let url = event.params["request"]["url"].as_str().unwrap_or_default();
                        if is_forbidden(url) {
                            shared.lock().unwrap().blocked.push(url.to_owned());
                        }
                    }
                    Ok(_) => {}
                    Err(broadcast::error::RecvError::Lagged(_)) => {
                        shared.lock().unwrap().lost_events = true
                    }
                    Err(broadcast::error::RecvError::Closed) => return,
                }
            }
        });
        Self { record, task }
    }

    /// Fails when any request left loopback or the guard could not see every request.
    pub fn verdict(self) -> Result<(), String> {
        self.task.abort();
        let record = self.record.lock().unwrap();
        if record.lost_events {
            return Err("the network guard lost browser events".into());
        }
        match record.blocked.as_slice() {
            [] => Ok(()),
            blocked => Err(format!(
                "the browser attempted forbidden nonloopback requests: {blocked:?}"
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{is_forbidden, is_loopback};

    #[test]
    #[cfg_attr(feature = "browser-ci", ignore = "runs with the browser journeys")]
    fn only_plain_loopback_origins_pass() {
        for url in [
            "http://127.0.0.1:8080/ui/",
            "http://localhost/x",
            "ws://[::1]:9/s",
        ] {
            assert!(is_loopback(url), "{url}");
        }
        for url in [
            "https://forbidden.example/",
            "http://user@127.0.0.1/",
            "http://127.0.0.1.example/",
        ] {
            assert!(!is_loopback(url) && is_forbidden(url), "{url}");
        }
        for url in [
            "data:image/png;base64,AA",
            "chrome://resources/x.svg",
            "http://127.0.0.1:9/ui/",
        ] {
            assert!(!is_forbidden(url), "{url}");
        }
    }
}
