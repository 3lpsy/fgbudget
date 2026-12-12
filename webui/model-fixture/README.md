# fgbudget-webui-model-fixture

`FixtureBackend`: every `fgbudget-webui-model` `Backend` trait on an invented household held in
memory, so the whole UI runs with no server. It validates as a server would and computes month
figures with `fgbudget-actual-math`. Its clock stands still at 16 November 2026.

- `app` builds it only with its `fixture` feature: the browser journeys' and the screenshots'
  bundle, never the one the server embeds. `ci.toml`'s `web` target leaves `src/` out of
  its inputs for that reason, and the explicit `[lib]` path lets Cargo load the crate without it.
- Screen crates take it as a dev-dependency, so their tests run on the same household.
- `seed*.rs` build the household; `state.rs` holds it; one file per section implements its
  trait; `tests/` checks it behaves as `docs/internal/API.md` says the server does.
