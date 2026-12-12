// fgbudget's use of the shared loader: its options group month routes, mark the Assistant's streams as long-lived, and
// its sign-in handovers lose their tokens.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const source = readFileSync(new URL("../src/rum.js", import.meta.url), "utf8");
const options = JSON.parse(readFileSync(new URL("../src/rum-options.json", import.meta.url), "utf8"));
const loader = await import(`data:text/javascript;base64,${Buffer.from(source).toString("base64")}`);
globalThis.location = { host: "budget.example", origin: "https://budget.example" };

function server_error(url, status = 500, method = "GET") {
  const event = { type: "error", error: { source: "network", type: "Error", message: "failed", resource: { url, method, status_code: status } } };
  assert.equal(loader.rum_scrub(event, {}, options), true);
  return event;
}

test("month and id routes group by template, not by the month or the id", () => {
  const november = server_error("/api/v1/months/2026-11/categories/3f2b8c1e-9d4a-4f6b-8e2a-1c5d7e9f0a1b?budget=b1");
  const december = server_error("/api/v1/months/2026-12/categories/53ee410e-d86c-42bb-9802-f7890c648bf7?budget=b1");
  assert.equal(november.context.route, "/api/v1/months/*/categories/*");
  assert.equal(november.error.fingerprint, december.error.fingerprint);
  assert.equal(november.context.url, "/api/v1/months/2026-11/categories/3f2b8c1e-9d4a-4f6b-8e2a-1c5d7e9f0a1b?budget=b1");
  assert.equal(server_error("/api/v1/accounts/3f2b8c1e-9d4a-4f6b-8e2a-1c5d7e9f0a1b/close", 409, "POST").context.route, "/api/v1/accounts/*/close");
  assert.notEqual(november.error.fingerprint, server_error("/api/v1/months/2026-11/hold").error.fingerprint);
});

test("the sign-in callback's token and a handed-over key never leave the page", () => {
  const view = { type: "view", view: { url: "https://budget.example/openid-cb?token=abc.def-123", referrer: "https://budget.example/budget#token=fgb_0123456789abcdef" } };
  assert.equal(loader.rum_scrub(view, {}, options), true);
  assert.equal(view.view.url, "https://budget.example/openid-cb?token=[redacted]");
  assert.equal(view.view.referrer, "https://budget.example/budget#token=[redacted]");
});

test("a credential pair after an ordinary key is still redacted", () => {
  for (const [input, expected] of [
    ["error: token=abc123", "error: token=[redacted]"],
    ["store open failed: password=hunter2", "store open failed: password=[redacted]"],
    ["msg: api_key=xyz", "msg: api_key=[redacted]"],
  ]) {
    assert.equal(loader.rum_redact(input), expected);
    assert.equal(loader.rum_redact(expected), expected);
  }
});

test("only authentication sessions are redacted; a record's session_id is sent", () => {
  assert.equal(loader.rum_redact("workout session_id=123 saved"), "workout session_id=123 saved");
  for (const name of ["session", "session_token", "sessionid", "JSESSIONID"]) {
    assert.equal(loader.rum_redact(`${name}=abc`), `${name}=[redacted]`);
  }
  assert.equal(loader.rum_redact("Cookie: sessionid=abc"), "Cookie: [redacted]");
});

test("the loader accepts fgbudget's options and starts the SDK with them", async () => {
  const fresh = await import(`data:text/javascript;base64,${Buffer.from(source + "\n// fresh").toString("base64")}`);
  let init = null;
  globalThis.O2_RUM = { init(config) { init = config; }, setTrackingConsent() {}, setUser() {}, clearUser() {}, stopSession() {} };
  globalThis.document = { createElement() { return {}; }, head: { appendChild(script) { script.onload(); } } };
  fresh.rum_start({ site: "", organization: "example", client_token: "fixture", service: "fgbudget", env: "test",
    version: "0.1.0", session_sample_rate: 100, tracing_enabled: true }, "/vendor/openobserve-rum.js", options);
  assert.notEqual(init, null);
  assert.equal(init.service, "fgbudget");
});

test("an Assistant stream is kept when it fails, never for its duration", () => {
  const turns = "https://budget.example/api/v1/assistant/conversations/53ee410e-d86c-42bb-9802-f7890c648bf7/turns";
  const slow = { type: "resource", resource: { url: turns, type: "fetch", status_code: 200, duration: 30e9 } };
  assert.equal(loader.rum_scrub(slow, {}, options), false);
  const failed = { type: "resource", resource: { url: turns, type: "fetch", status_code: 502, duration: 30e9 } };
  assert.equal(loader.rum_scrub(failed, {}, options), true);
  const listing = { type: "resource", resource: { url: "https://budget.example/api/v1/transactions", type: "fetch", status_code: 200, duration: 2e9 } };
  assert.equal(loader.rum_scrub(listing, {}, options), true);
});
