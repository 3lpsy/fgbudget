//! Where the journeys find the candidates: forge-ci hands the server as a read-only file input
//! and the fixture bundle as a projected directory; local runs build both.
use std::path::PathBuf;

/// forge-ci's browser gate sets FORGE_CI_BROWSER_REQUIRED; a missing tool or input then fails.
pub fn is_required() -> bool {
    ["FORGE_CI_BROWSER_REQUIRED", "FGBUDGET_E2E_REQUIRED"]
        .iter()
        .any(|name| std::env::var(name).is_ok_and(|value| value == "1"))
}

/// Skips a journey on a machine without the browser or inputs, unless they are required.
pub fn skip(reason: &str) {
    assert!(
        !is_required(),
        "browser journeys are required, but {reason}"
    );
    eprintln!("skipping: {reason}");
}

/// The candidate server executable, as forge-ci's SERVER file input or a local build.
pub fn server_binary() -> Option<PathBuf> {
    ["FORGE_CI_INPUT_SERVER_PATH", "FGBUDGET_E2E_BINARY"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

/// Prepared test executables run in a different workspace from the compiler.
pub(crate) fn workspace() -> PathBuf {
    if std::env::var_os("FORGE_CI_INPUT_BROWSER_HARNESS_PATH").is_some() {
        std::env::current_dir().expect("browser run needs a working directory")
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
    }
}

/// The bundle built with the `fixture` feature, which the journeys serve instead of the one
/// the candidate embeds: FGBUDGET_E2E_UI_DIR, else `dist-fixture/` from `just
/// cargo-ui-build-fixture`, else `dist/fixture/`, where forge-ci projects it.
pub fn ui_dir() -> Option<PathBuf> {
    let root = workspace();
    std::env::var_os("FGBUDGET_E2E_UI_DIR")
        .map(PathBuf::from)
        .into_iter()
        .chain([root.join("dist-fixture"), root.join("dist/fixture")])
        .filter_map(|dir| dir.canonicalize().ok())
        .find(|dir| dir.join("index.html").is_file())
}
