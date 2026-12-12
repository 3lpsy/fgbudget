//! One candidate server, every requested case in order, then a clean stop before the result
//! is written.
use std::fs::{DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

use serde_json::{Value, json};

use crate::http::Http;
use crate::request::Request;
use crate::server::Server;
use crate::{Outcome, cases};

/// The image's user and the probe worker's: the candidate is checked as who it runs as.
pub const CONTRACT_ID: u32 = 10001;

pub struct Context<'a> {
    pub request: &'a Request,
    pub server: &'a Server,
    pub http: &'a Http,
}

pub async fn check(request: &Request) -> Outcome {
    let (uid, gid) = (
        rustix::process::geteuid().as_raw(),
        rustix::process::getegid().as_raw(),
    );
    if (uid, gid) != (CONTRACT_ID, CONTRACT_ID) {
        return Err(format!(
            "the candidate must run as {CONTRACT_ID}:{CONTRACT_ID}, not {uid}:{gid}"
        ));
    }
    let executable = request.executable();
    let info = std::fs::symlink_metadata(&executable)
        .map_err(|e| format!("{}: {e}", executable.display()))?;
    if !info.is_file() || info.mode() & 0o111 == 0 {
        return Err(format!(
            "{} is not an executable file",
            executable.display()
        ));
    }
    let state = request.work_root.join("server");
    DirBuilder::new()
        .mode(0o700)
        .create(&state)
        .map_err(|e| format!("cannot create the server state: {e}"))?;
    let outcome = serve(request, &executable, &state).await;
    let removed =
        std::fs::remove_dir_all(&state).map_err(|e| format!("cannot remove the server state: {e}"));
    let cases = outcome?;
    removed?;
    let report = json!({"schema": 1, "cases": cases, "is_cleanup_complete": true});
    // create_new refuses a link left at the path as well as a file.
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&request.results_path)
        .and_then(|mut file| file.write_all(report.to_string().as_bytes()))
        .map_err(|e| format!("cannot write the result: {e}"))
}

async fn serve(request: &Request, executable: &Path, state: &Path) -> Outcome<Vec<Value>> {
    let mut server = Server::start(executable, state)?;
    let http = Http::new(&server.base)?;
    let mut passed = Vec::new();
    let mut failure = server.ready(&http).await.err();
    for case in &request.inventory {
        if failure.is_some() {
            break;
        }
        let context = Context {
            request,
            server: &server,
            http: &http,
        };
        match run_case(&context, case).await {
            Ok(()) => passed.push(json!({"id": case, "status": "passed"})),
            Err(error) => failure = Some(format!("{case}: {error}")),
        }
    }
    let stopped = server.stop().await;
    if let Some(error) = failure.or(stopped.err()) {
        let tail = server.log_tail();
        return Err(format!("{error}\n--- server log tail ---\n{tail}"));
    }
    Ok(passed)
}

async fn run_case(context: &Context<'_>, case: &str) -> Outcome {
    match case {
        "health" => cases::health(context).await,
        "ui" => cases::ui(context).await,
        "data" => cases::data(context),
        "layout" => cases::layout(context),
        "reference-pdf" => cases::reference_pdf(context).await,
        other => Err(format!("unknown case {other}")),
    }
}
