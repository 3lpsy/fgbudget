//! Upstream's own client against the candidate with recurring items on: every step of
//! `tests/compat/client`, sync both ways, `/api/v1` beside the client and recurring items both ways.
use fgbudget_e2e::{
    Outcome, Server, client_version, client_work, ensure, same, server_binary, skip,
};

const CONFIG: &str = "dev_mode = true\n[recurring]\nenabled = true\n";

/// The client check with no step skipped, then the client it ran must be the Actual release
/// the server answers as.
async fn check(server: &Server, work: &std::path::Path) -> Outcome {
    let key = server.dev_token("compat", false)?;
    let base = &server.base;
    let said =
        tokio::task::block_in_place(|| fgbudget_e2e::upstream_check(base, &key, work, None))?;
    // A step skips itself when its feature is off, which here would be a server that lost it.
    ensure(
        !said.contains("skipped:"),
        &format!("a step was skipped:\n{said}"),
    )?;
    let client = reqwest::Client::builder().no_proxy().build();
    let client = client.map_err(|e| e.to_string())?;
    let info = client.get(format!("{base}/info")).send().await;
    let info = info.map_err(|e| format!("/info: {e}"))?;
    let info = info.text().await.map_err(|e| format!("/info: {e}"))?;
    let info: serde_json::Value =
        serde_json::from_str(&info).map_err(|e| format!("/info: {e}: {info}"))?;
    let advertised = info["build"]["version"].as_str().unwrap_or_default();
    same(
        client_version(work)?.as_str(),
        advertised,
        "the client's version against the server's actual_version",
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "upstream's client: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn upstream_client_agrees_with_the_server_on_every_step() {
    let Some(binary) = server_binary() else {
        skip("no candidate server (FORGE_CI_INPUT_SERVER_PATH or FGBUDGET_E2E_BINARY)");
        return;
    };
    let scratch = tempfile::tempdir().unwrap_or_else(|error| panic!("{error}"));
    let work = client_work(scratch.path()).unwrap_or_else(|error| panic!("{error}"));
    let Some(work) = work else {
        skip("no upstream client (FORGE_CI_INPUT_CLIENT_PATH or FGBUDGET_E2E_COMPAT_WORK)");
        return;
    };
    let started = Server::start_with(&binary, None, CONFIG).await;
    let server = started.unwrap_or_else(|error| panic!("{error}"));
    let checked = check(&server, &work).await;
    let log = server.log();
    let stopped = server.stop().await;
    if let Err(error) = checked.and(stopped) {
        panic!("{error}\nthe server's last lines:\n{log}");
    }
}
