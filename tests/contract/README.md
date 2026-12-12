# Contract tests

The web UI's HTTP client (`webui/apiclient`) against the real server, method by method, so
`docs/internal/API.md`, the client and the handlers cannot drift apart unnoticed.

- `src/server.rs`: `Household` builds the state `serve` builds, from a config file that turns
  `dev_mode` on, and serves the router on a loopback port. `with_budget()` adds a budget and
  its owner's key, from `served_state`, the wiring `serve` itself uses; `with_bridge()` also switches on bank sync and a suggesting model, pointed
  at the loopback fakes of `crates/bridge-fixtures`.
- `src/transport.rs`: the client's `Transport` over `reqwest`, the native twin of the
  browser's fetch.
- `tests/`: one file per backend trait (`session`, `settings`, `accounts`, `categories`,
  `months`, `transactions` with its merge methods in `merges`, `payees`, `rules`, `reports`,
  `observe` for the notices, status and logs, `pages` for every list read by cursor, two
  pages or more each, `proposals`, `recurring`, `mail` and `reference` on a server with each switched on,
  `assistant` against the scripted model of `FakeChat`, `activity` for the log proposals
  leave), plus the optional features with everything off
  (`bridge_off`) and on (`bridge_on`), and `mcp`, the MCP endpoint from the config file
  over plain HTTP, its proposal read back by the client. Every method of every trait has at
  least one test that calls it through the client and asserts the typed answer; refusals are
  asserted as the `BackendError` the UI acts on.

A test name starts with `contract_` (`proposals_` in `proposals`, `recurring_` in `recurring`,
`mail_` in `mail`, `reference_` in `reference`, `activity_` in `activity`, `mcp_` in `mcp`, `assistant_` in `assistant`), so
a failure in a CI log names the method.

Run them with `just cargo-contract`. In CI the `test-contract` gate runs them on every push,
and `test-clippy-contract` lints the crate. The package sits outside the default members:
it depends on both the server and the web UI, and neither depends on the other.
