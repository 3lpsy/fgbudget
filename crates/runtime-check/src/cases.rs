//! What a deployment relies on: the health endpoint, the embedded web UI, writes only under
//! the data directory, and the packaged image's working directory and environment.
use std::collections::BTreeSet;
use std::path::Path;

use crate::Outcome;
use crate::run::Context;
use crate::server::ACTUAL_VERSION;

/// Directives the UI's policy must carry: same-origin code, WebAssembly, no framing.
const POLICY: [&str; 3] = [
    "script-src 'self' 'wasm-unsafe-eval';",
    "connect-src 'self';",
    "frame-ancestors 'none'",
];
/// Everything a server that only answered reads may leave in its data directory.
const DATA_ENTRIES: [&str; 5] = [
    "server.db",
    "server.db-wal",
    "server.db-shm",
    "server.lock",
    "budgets",
];
/// The image contract: an empty working directory, and /data for the data and SQLite's
/// temporary files, so nothing else is written.
const IMAGE_WORKING_DIR: &str = "var/empty";
const IMAGE_DATA_DIR: &str = "/data";

/// `GET /info` is the probe endpoint: public, and answered only once the database is migrated.
pub async fn health(context: &Context<'_>) -> Outcome {
    let reply = context.http.ok("/info").await?;
    reply.ensure_type("/info", "application/json")?;
    let info: serde_json::Value =
        serde_json::from_slice(&reply.body).map_err(|e| format!("GET /info: invalid JSON: {e}"))?;
    if info.pointer("/build/version").and_then(|v| v.as_str()) != Some(ACTUAL_VERSION) {
        return Err(format!("GET /info does not advertise {ACTUAL_VERSION}"));
    }
    let about: serde_json::Value =
        serde_json::from_slice(&context.http.ok("/api/v1/about").await?.body)
            .map_err(|e| format!("GET /api/v1/about: invalid JSON: {e}"))?;
    if about.pointer("/data/version").and_then(|v| v.as_str()) != Some(env!("CARGO_PKG_VERSION")) {
        return Err("the running server advertises a different Budget release".into());
    }
    Ok(())
}

/// The embedded bundle: the page, every file it loads, a client route and a missing file.
pub async fn ui(context: &Context<'_>) -> Outcome {
    let http = context.http;
    let index = http.ok("/").await?;
    index.ensure_type("/", "text/html")?;
    let policy = index
        .header("content-security-policy")
        .ok_or("/ sends no Content-Security-Policy")?;
    if let Some(missing) = POLICY.iter().find(|directive| !policy.contains(*directive)) {
        return Err(format!("the UI policy lacks `{missing}`: {policy}"));
    }
    let html = String::from_utf8_lossy(&index.body);
    for (file, expected) in [
        ("/bootstrap.js", "text/javascript"),
        ("/assets/fg.css", "text/css"),
    ] {
        if !html.contains(&format!("\"{file}\"")) {
            return Err(format!("index.html does not load {file}"));
        }
        http.ok(file).await?.ensure_type(file, expected)?;
    }
    http.ok("/fgbudget.js")
        .await?
        .ensure_type("/fgbudget.js", "text/javascript")?;
    let wasm = http.ok("/fgbudget_bg.wasm").await?;
    wasm.ensure_type("/fgbudget_bg.wasm", "application/wasm")?;
    let etag = wasm
        .header("etag")
        .ok_or("the embedded WASM has no validator")?;
    if !etag.starts_with('"') || wasm.header("cache-control") != Some("no-cache") {
        return Err("the embedded WASM lacks its strong cache validator".into());
    }
    let cached = http.conditional("/fgbudget_bg.wasm", Some(etag)).await?;
    if cached.status != 304 || !cached.body.is_empty() || cached.header("etag") != Some(etag) {
        return Err("a matching WASM validator did not return a bodyless 304".into());
    }
    if http.get("/bundle.json").await?.status != 404 {
        return Err("the private bundle inventory is publicly visible".into());
    }
    if !wasm.body.starts_with(b"\0asm") {
        return Err("/fgbudget_bg.wasm is not a WebAssembly module".into());
    }
    if http.ok("/budget").await?.body != index.body {
        return Err("a client route does not answer the page".into());
    }
    match http.get("/missing.js").await?.status {
        404 => Ok(()),
        status => Err(format!("a missing file answered {status}, not 404")),
    }
}

fn entries(directory: &Path) -> Outcome<BTreeSet<String>> {
    let read = |e: std::io::Error| format!("cannot list {}: {e}", directory.display());
    let mut names = BTreeSet::new();
    for entry in std::fs::read_dir(directory).map_err(read)? {
        names.insert(
            entry
                .map_err(read)?
                .file_name()
                .to_string_lossy()
                .into_owned(),
        );
    }
    Ok(names)
}

/// The server wrote its database into the data directory and nothing anywhere else it could:
/// its working directory is still empty, as a read-only root filesystem requires.
pub fn data(context: &Context<'_>) -> Outcome {
    let found = entries(&context.server.data_dir)?;
    if !found.contains("server.db") {
        return Err("the data directory holds no server.db".into());
    }
    if let Some(stray) = found
        .iter()
        .find(|name| !DATA_ENTRIES.contains(&name.as_str()))
    {
        return Err(format!("the data directory holds an unexpected {stray}"));
    }
    match entries(&context.server.working_dir)?.first() {
        Some(stray) => Err(format!("the server wrote {stray} in its working directory")),
        None => Ok(()),
    }
}

/// The packaged image: the harness starts as the image's process does, so its working
/// directory and environment are the contract's.
pub fn layout(context: &Context<'_>) -> Outcome {
    let root = context
        .request
        .image_root()
        .ok_or("layout needs an image bundle root ending in /usr/local")?;
    let resolve = |path: &Path| {
        path.canonicalize()
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let cwd =
        std::env::current_dir().map_err(|e| format!("cannot read the working directory: {e}"))?;
    if resolve(&cwd)? != resolve(&root.join(IMAGE_WORKING_DIR))? {
        return Err(format!(
            "the working directory is {}, not the image's /{IMAGE_WORKING_DIR}",
            cwd.display()
        ));
    }
    for variable in ["FGBUDGET_DATA_DIR", "TMPDIR"] {
        if std::env::var(variable).as_deref() != Ok(IMAGE_DATA_DIR) {
            return Err(format!(
                "the image does not set {variable}={IMAGE_DATA_DIR}"
            ));
        }
    }
    Ok(())
}

/// The packaged musl executable must install its filter and read a normal PDF as the image user.
pub async fn reference_pdf(context: &Context<'_>) -> Outcome {
    let order = include_bytes!("../../reference-pdf/fixtures/order.pdf");
    let permit = fgbudget_reference_pdf::reserve().map_err(|error| error.to_string())?;
    let text =
        fgbudget_reference_pdf::extract(permit, &context.request.executable(), order.to_vec(), 100)
            .await
            .map_err(|error| error.to_string())?;
    if text.trim() == "Harbor Books order" {
        Ok(())
    } else {
        Err("The PDF worker did not return the order text".to_owned())
    }
}
