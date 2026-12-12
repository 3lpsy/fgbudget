# fgbudget-webui-logging

Browser logging and opt-in monitoring (RUM). `docs/internal/DEPLOYMENT.md` ("Browser
monitoring") has the settings and what is collected.

- `init()`: call before the app launches. `log` records go to the browser console and a panic
  is reported there with its location; a release build has no other panic hook. With monitoring
  on, each panic and `error!` record also reaches it with its message and location.
- `use_rum()`: call once below `BackendProvider`. After sign-in it reads `GET /api/v1/rum-config`;
  when the answer carries `rum` settings it loads `/vendor/openobserve-rum.js` through
  `src/rum.js`. Without settings nothing is loaded and nothing is sent. The SDK is told the
  account's ID, and every failed API call (`fgbudget_webui_apiclient::on_failure`) is reported
  with its method, status, URL, route template and the server's error body.
  With tracing enabled, first-party calls under `/api/v1/` carry a traceparent. A build with
  `FGBUDGET_SOURCE_REVISION` set to a commit id names it to the SDK.
- `src/rum.js` and `rum-sdk.toml` match the shared v3 loader and SDK pins byte for byte.
  `src/tests.rs` also pins the local mirror-only fetch script. The loader validates every
  setting and sends each event with the detail that identifies its bug. `rum_redact` removes
  credentials, session tokens and GPS coordinates from every URL, message, stack and context
  field, and nothing else. `src/rum-options.json` names the month routes errors group by, the
  traced prefix and the Assistant's long-lived streams.
- `rum-sdk.toml` pins the SDK for `ci/webui/build.sh`; `ci/internal/native/web-bundle.toml`
  pins the same bytes for forge-ci. A test fails when the two differ.
- `tests/rum.test.mjs` runs the loader and the fetch script under Node's test runner, as liftfg's
  copy is run, and `tests/rum-options.test.mjs` runs fgbudget's options against it: CI's
  `test-rum` gate, or `node --test webui/logging/tests/*.test.mjs`.

Monitoring is off by default and turned on only by the server's runtime configuration
(`[ui.rum]`). No site, organization or token is in this repository, the bundle or the image.
