//! Exercise the pinned loader and the product's path allowlist in the browser CI worker.
#[test]
#[ignore = "browser monitoring contract: the forge-ci browser gate supplies Node"]
fn browser_trace_context_requires_a_signed_in_first_party_request() {
    let loader = serde_json::json!(include_str!("../../../webui/logging/src/rum.js"));
    let options = include_str!("../../../webui/logging/src/rum-options.json");
    let assertions = include_str!("rum/trace.mjs");
    for enabled in [false, true] {
        let script = format!(
            "const loader = {loader}, enabled = {enabled}, options = {options};\n{assertions}"
        );
        // Forked under the lock, so no journey's candidate copy is open for writing.
        let spawning = crate::spawning::spawning();
        let child = std::process::Command::new("node")
            .args(["--input-type=module", "--eval", &script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn();
        drop(spawning);
        let result = child
            .and_then(std::process::Child::wait_with_output)
            .expect("Node must be available to the browser CI gate");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
    }
}
