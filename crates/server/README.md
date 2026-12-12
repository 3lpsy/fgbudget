# fgbudget-server

The `fgbudget-server` binary. It wires the other crates together and serves the embedded web UI.

- `fgbudget-server serve [--config <path>] [flags]`: every setting of `config.example.toml` has
  a flag (`ServeArgs`, which fills `fgbudget-config`'s `Overrides`). Flags win over the
  environment and the file.
  `fgbudget-server --version` prints `fgbudget-server <version>`.
- `serve` starts, in order: logging, configuration (`.env`, the file, the environment, flags),
  the data directory, `server.db` inside it (created and migrated), the OpenID client (its
  secret file and CA bundle are read now, the provider is not contacted), then the one listener
  (`listen`): the router with the web UI as its fallback. Without `[openid]` and `public_url`
  the server starts and nobody can sign in.
- With `declared_dir` set, `serve` reconciles the declared budgets (`fgbudget-declared`) after the
  database opens and before it listens. A failure is logged as an error and the server serves
  the budgets it has.
- `fgbudget-server declared plan|apply [flags]` does that without serving: `plan` prints the
  steps, one a line, and stores nothing; `apply` takes them.
- `serve` and `declared apply` hold an exclusive advisory lock on `server.lock` in the data
  directory (`lock_data_dir`), so a second writer of budget files refuses with a message. `plan`
  takes none, and neither does `dev-key`: it writes only `server.db` rows, which SQLite locks.
- `config check [flags]` (`check_config`) resolves the settings as `serve` would and prints each
  with its source (default, file, env, flag), secrets redacted. It opens nothing; a setting a
  start would refuse fails it with the same message. With `--files` it also opens every
  configured secret and CA file and fails naming each setting whose file is unusable.
- `backup --to <dir>` (`run_backup`) writes one snapshot with `fgbudget-backup` and prints its
  path. It takes no lock at all, so it runs beside a server.
  With `declared_people_file` the people of the declared budgets come from that file.
- SIGTERM or Ctrl-C stops accepting and lets open requests finish.
- Connections get `TCP_NODELAY` and are served by `fgbudget-listener` within the `http`
  settings: the header and keep-alive timeouts and the connection cap.
- `app(state, ui_dir)` is the whole application without a socket; `tests/` drives it.

## Web UI

The CI executable carries the verified production web tar after the native ELF. At startup it
reads the bounded trailer from its own file and validates the inventory before accepting requests.
For a local Cargo build, `just cargo-ui-build` fills the compile-time `dist/` directory.
`ui_dir` serves a directory instead, read per request, for UI development.

- A miss without a file extension is a client route and gets `index.html`.
- A local build with an empty `dist/` answers 503 with a hint. A corrupt packaged candidate fails startup.
- File names are the same in every build, so every file is `Cache-Control: no-cache` with an
  `ETag` of its content: a browser always asks, and gets a 304 until a new build.
- The embedded bundle is compressed once at start (`assets::warm`: brotli and gzip, in the
  background, sizes logged) and served from the binary's own bytes without a copy. Each coding
  has its own strong `ETag`. A `ui_dir` bundle is compressed as it is sent, with a weak one.
- Every response carries `X-Content-Type-Options: nosniff`. Referrers stay private by default;
  the MCP consent page uses `same-origin` so its form POST carries the origin checked by the server.
- The UI uses a Content-Security-Policy of same-origin scripts, styles and connections, WebAssembly and no
  framing. The UI must not rely on inline scripts or inline styles.
