# fgbudget-trace-context

Names the units of work worth a span and carries their trace context across asynchronous work.
It installs no provider, exporter, worker or network client: until `fgbudget-telemetry` does,
every span here is a no-op and only the `tracing` side remains.

- `Operation`: the fixed vocabulary (`sync.apply`, `oidc.token`, `model.chat`, ...). A span's
  name is always one of these, never text from a request or a budget.
- `operation(name, future)` and `operation_result(name, future)`: one span around a unit. The
  second marks the span failed when the unit returns `Err`. A unit that is dropped before it
  ends is marked cancelled, or failed when a panic dropped it. `Unit::run_reported(future,
  reason)` says only `reason(&error)` on the closing line, for an error whose text can hold a
  URL, a path, a token or an upstream's words.
- `Unit::new(name).with_model(..).with_budget(..).with_job(..).with_items(..)`: the same with
  the attributes a span may carry. Values are checked: an id, a model name or a count, never
  free text.
- An outbound unit (`Operation::destination`: `openid`, `simplefin`, `s3`, `model`) is a client
  span that names its destination's kind, never its host. Inside it `note_status(code)`,
  `note_resends(count)`, `note_peer(host, path)` and `note_upstream_code(code)` record what
  its one closing line says: `outbound call finished` at debug, or a warning when it failed,
  was answered outside what `Operation::is_answer` expects (2xx), was dropped or took longer
  than `set_slow_outbound_threshold`.
  `traceparent()` is the header that continues the trace at a service that reads it.
- Each unit also opens a `tracing` span with `op` and, when known, `trace_id`, `budget_id`,
  `model` and the `run_id` of `with_run`, so every line logged inside carries them. Work
  inside the process logs one `debug` line with its `elapsed_ms` when it ends.
- `Carried::current()` and `run(future)`: the trace and `tracing` span work was handed over in,
  for a task that runs it later. `in_current_context(future)` is the same for a spawned
  future, `in_current_context_blocking(work)` for a `spawn_blocking` closure.
- `parent(headers)`: the validated W3C `traceparent` of a request, without baggage.
- `current_identity()`: the trace and span ids of the current context, for log lines.
- `database_query(elapsed)`: a `database.query` span under the current one, and a warning with
  no statement in it when the query took longer than `set_slow_query_threshold`.
- `count_statements(future)`: how many statements the unit ran on either database and how long
  they took, carried in the trace context; a scope adds its totals to the one around it.
- `note_actor(id)`, `note_budget(id)`: who asks and for which budget, on the request's span.

Never pass a token, a body, a payee or an amount to anything here.
