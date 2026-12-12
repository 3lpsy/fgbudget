import assert from "node:assert/strict";

const { rum_start, rum_set_user, rum_clear_user } = await import(
  "data:text/javascript;base64," + Buffer.from(loader).toString("base64")
);
const origin = "https://budget.example.test";
globalThis.location = new URL(origin);
let init, consent;
globalThis.O2_RUM = {
  init(config) { init = config; },
  setTrackingConsent(value) { consent = value; },
  setUser() {}, clearUser() {}, stopSession() {}
};
globalThis.document = {
  createElement() { return {}; },
  head: { appendChild(script) { script.onload(); } }
};
rum_start({site: "", organization: "example", client_token: "fixture", service: "example",
  env: "test", version: "1", session_sample_rate: 100, tracing_enabled: enabled},
  "/vendor/openobserve-rum.js", options);
assert.equal(init.propagateTraceBaggage, false);
assert.equal(init.trackingConsent, "not-granted");
const route = origin + "/api/v1/transactions/summary";
const matches = (url) => init.allowedTracingUrls.some(entry => entry.match(url));
assert.equal(matches(route), false);
rum_set_user("53ee410e-d86c-42bb-9802-f7890c648bf7");
assert.equal(consent, "granted");
assert.equal(matches(route), enabled);
// Every first-party API call of a signed-in page is traced, these credential calls included: a traceparent is two
// random ids to the page's own origin. The relay, the SDK file, other origins and plain HTTP never are.
for (const path of ["/api/v1/sign-in", "/api/v1/sign-out", "/api/v1/session/cookie", "/api/v1/api-keys/page"])
  assert.equal(matches(origin + path), enabled, path);
for (const path of ["/api/v1/transactions", "/api/v1/notices/unread-count", "/api/v1/months/2026-11"])
  assert.equal(matches(origin + path), enabled);
for (const url of [origin + "/rum/v1/example/rum", origin + "/vendor/openobserve-rum.js",
    "https://budget.example.test.other.example/api/v1/transactions/summary",
    "http://budget.example.test/api/v1/transactions/summary"]) assert.equal(matches(url), false);
if (enabled) assert.deepEqual(init.allowedTracingUrls[0].propagatorTypes, ["tracecontext"]);
const trace = "12345678123456781234567812345678", span = "8765432187654321";
const event = {type: "resource", resource: {url: route + "?budget=private", type: "fetch", duration: 2e9}};
const response = {url: route, headers: new Headers({traceparent: "00-" + trace + "-" + span + "-01"})};
assert.equal(init.beforeSend(event, {response}), true);
assert.equal(event.resource.url, route + "?budget=private");
assert.equal(event.context?.server_trace_id, enabled ? trace : undefined);
assert.equal(event.context?.server_span_id, enabled ? span : undefined);
rum_clear_user();
assert.equal(consent, "not-granted");
assert.equal(matches(route), false);
// Signed out, sign-in and every other call carry none.
for (const path of ["/api/v1/sign-in", "/api/v1/session/cookie"]) assert.equal(matches(origin + path), false, path);
