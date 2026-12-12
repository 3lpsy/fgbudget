//! Upstream's own client check (`tests/compat/client/run.sh`) against a running server. CI hands
//! the client over as the CLIENT file input; locally `run.sh` installs the same lockfile.
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::Value;

use crate::Outcome;
use crate::spawning::spawning;

/// Where the check can run: the CLIENT input unpacked into `scratch`, else the directory
/// FGBUDGET_E2E_COMPAT_WORK names. None when neither is given.
pub fn client_work(scratch: &Path) -> Outcome<Option<PathBuf>> {
    let Some(archive) = std::env::var_os("FORGE_CI_INPUT_CLIENT_PATH") else {
        return Ok(std::env::var_os("FGBUDGET_E2E_COMPAT_WORK").map(PathBuf::from));
    };
    let mut command = Command::new("tar");
    command.arg("-xzf").arg(archive).arg("-C").arg(scratch);
    let output = run(command).map_err(|e| format!("unpack the client: {e}"))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        return Err(format!("unpack the client: {}", said.trim()));
    }
    Ok(Some(scratch.to_owned()))
}

/// Runs every step against the server at `base` with an `fgb_` key, or with `budget` steps 7
/// and 8 on that budget. Answers the script's own lines, one or more a step; a failure is them.
pub fn upstream_check(base: &str, key: &str, work: &Path, budget: Option<&str>) -> Outcome<String> {
    let script = crate::inputs::workspace().join("tests/compat/client/run.sh");
    let mut command = Command::new("bash");
    command.arg(script).args([base, key]).arg(work).args(budget);
    let output = run(command).map_err(|e| format!("run the client check: {e}"))?;
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() {
        return Ok(said);
    }
    Err(format!("upstream's client disagrees:\n{said}"))
}

/// The version of `@actual-app/api` installed in `work`: what the check ran as.
pub fn client_version(work: &Path) -> Outcome<String> {
    let manifest = work.join("node_modules/@actual-app/api/package.json");
    let text = std::fs::read_to_string(&manifest).map_err(|e| format!("read the client: {e}"))?;
    let parsed: Value = serde_json::from_str(&text).map_err(|e| format!("the client: {e}"))?;
    let version = parsed["version"]
        .as_str()
        .ok_or("the client names no version")?;
    Ok(version.to_owned())
}

fn run(mut command: Command) -> std::io::Result<Output> {
    command.stdin(Stdio::null());
    let spawning = spawning();
    let child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    drop(spawning);
    child?.wait_with_output()
}
