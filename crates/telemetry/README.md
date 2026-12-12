# fgbudget-telemetry

Optional export of traces to an OTLP/HTTP collector, in the shape the sibling projects use.
With `telemetry.tracing.enabled = false` (the default) nothing here runs: no provider, no
thread, no client, and the header file is never opened.

- `TracingRuntime::new(settings, version, revision)`: validates the settings, reads the private header
  file, starts the exporter thread and installs the global provider. `shutdown()` flushes
  within five seconds; dropping it does the same. `exit(code)` flushes, then ends the process.
- `trace_request`: the axum middleware. One `http.request.handle` server span per request,
  continued from a valid `traceparent` only when the peer is the front on loopback
  (`ConnectInfo`), answered with the span's own `traceparent` header. An event stream's span
  ends with the answer's head.
- `processor`: a queue of 256 spans sent in batches of 32. A full queue drops spans and counts
  them (`TracingRuntime::statistics`); it never blocks a request.
- `transport`: HTTPS only, protobuf, no redirects, no proxy, two-second timeouts.
- `outage`: a collector that stops taking batches is one `Telemetry export failed` warning at
  the 1st, 2nd, 4th... failed batch, with the collector's host and the reason, and one
  `Telemetry export recovered` line when it takes one again.
- `policy`: the allow-list. A span leaves only if its scope is `fgbudget.explicit`, its name is
  `http.request.handle`, `database.query` or an `Operation`'s, and every attribute is one of:
  method, route template, status, `error.type`, `db.system.name`, the actor id, the budget id,
  the worker job, the model name, the kind of destination of an outbound call, its resend count
  and its item count. Events and links are dropped. A token, a body, a payee or an
  amount has no attribute to travel in.

Settings are `[telemetry.tracing]` in `config.example.toml`; `docs/internal/DEPLOYMENT.md` says
what a deployment sets.
