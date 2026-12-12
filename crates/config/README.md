# fgbudget-config

Resolves and validates the server’s settings. Precedence: defaults, base TOML, saved
settings, `.env`, process environment, then flags.

- `SavedConfig`: admin-session settings editing with a revision, atomic private-file writes,
  resolved active and next-start values, and credential set state. The saved file is
  `settings.toml` in the data directory chosen before saved overrides. Every live variable
  and `dev_mode` can be saved; config-file selection stays a startup option.
- `Overrides`: the settings given as flags, one per key, with no parser: `fgbudget-server`'s
  `ServeArgs` owns the clap flags and fills it.
- `Environment::read()`: the process environment over the `FGBUDGET_*` lines of `.env` in the
  working directory. The file is read as data, so the process environment is never written.
- `load(args, lookup)`: `lookup` is the environment, injected so tests touch no process globals.
- The file is `--config`, else `FGBUDGET_CONFIG`, else `config.toml` in the working directory
  when it exists. Unknown keys are errors.
- An exported but blank variable counts as unset.
- An unknown `FGBUDGET_*` name is an error too, exported or in `.env`: `Environment::read()`
  refuses it and names the nearest setting (`known.rs` lists them all, and a test keeps the list
  equal to the names the source reads). Blank ones pass, as do the names the repository's own
  tools export: `FGBUDGET_E2E_*`, `FGBUDGET_URL`, `FGBUDGET_TOKEN`, `FGBUDGET_BUDGET_ID`,
  `FGBUDGET_SOURCE_REVISION`.
- No error repeats a configured value; a bad file is reported by line number only.
- `check_files(config)` opens every secret and CA file the settings name and answers with one
  line per unusable file, by setting, never a path or content (`config check --files`).
- `load_with_report(args, lookup)` also returns a `Report`: every setting by its variable's
  name, its value as text and its `Source` (default, file, saved, env or flag). A name in
  `SECRET_VARIABLES`, or one that reads as a credential, prints `<redacted>`; a variable set
  while its feature is off says it is not read. `fgbudget-server config check` prints it.
- `Locale::with_preferences(rows)`: the locale with a budget's own `LOCALE_PREFERENCES` rows over
  it, as an Actual client reads them. Its currency stays the server's.

| Key | Variable | Default | Rule |
|---|---|---|---|
| `listen` | `FGBUDGET_LISTEN` | `127.0.0.1:5006` | a socket address |
| `data_dir` | `FGBUDGET_DATA_DIR` | `data` | not empty |
| `actual_version` | `FGBUDGET_ACTUAL_VERSION` | `26.10.0` | three numbers joined by dots |
| `ui_dir` | `FGBUDGET_UI_DIR` | unset | not empty |
| `public_url` | `FGBUDGET_PUBLIC_URL` | unset | an http or https origin |
| `client_address_header` | `FGBUDGET_CLIENT_ADDRESS_HEADER` | unset | a header name |
| `dev_mode` | none, file only | `false` | needs a loopback `listen` |
| `default_budget` | `FGBUDGET_DEFAULT_BUDGET` | unset | a budget file id |
| `timezone` | `FGBUDGET_TIMEZONE` | `UTC` | an IANA zone name |
| `declared_dir` | `FGBUDGET_DECLARED_DIR` | unset | not empty |
| `declared_amounts_file` | `FGBUDGET_DECLARED_AMOUNTS_FILE` | unset | needs `declared_dir` |
| `declared_people_file` | `FGBUDGET_DECLARED_PEOPLE_FILE` | unset | needs `declared_dir` |
| `auth.token_expiration` | `FGBUDGET_AUTH_TOKEN_EXPIRATION` | `never` | `never`, `openid-provider` or seconds |
| `auth.user_creation_mode` | `FGBUDGET_AUTH_USER_CREATION_MODE` | `manual` | `manual` or `login` |
| `openid.issuer` | `FGBUDGET_OPENID_ISSUER` | unset | https, or http on loopback |
| `openid.client_id` | `FGBUDGET_OPENID_CLIENT_ID` | unset | 1 to 255 characters |
| `openid.client_secret_file` | `FGBUDGET_OPENID_CLIENT_SECRET_FILE` | unset | not empty |
| `openid.ca_file` | `FGBUDGET_OPENID_CA_FILE` | unset | not empty |
| `openid.connect_timeout_secs`, `openid.request_timeout_secs` | `FGBUDGET_OPENID_CONNECT_TIMEOUT_SECS`, `FGBUDGET_OPENID_REQUEST_TIMEOUT_SECS` | `10`, `20` | 1 to 120, 1 to 600 |
| `log.format` | `FGBUDGET_LOG_FORMAT` | `json` | `json` or `text` |
| `log.level` | `FGBUDGET_LOG_LEVEL` | `info` | `trace` to `error` |
| `log.slow_request_ms` | `FGBUDGET_LOG_SLOW_REQUEST_MS` | `1000` | 0 to 600000; 0 never warns |
| `log.slow_query_ms` | `FGBUDGET_LOG_SLOW_QUERY_MS` | `200` | 0 to 600000; 0 never warns |
| `log.slow_outbound_ms` | `FGBUDGET_LOG_SLOW_OUTBOUND_MS` | `30000` | 0 to 600000; 0 never warns |
| `log.buffer_events` | `FGBUDGET_LOG_BUFFER_EVENTS` | `2000` | 0 to 100000; 0 keeps none |
| `log.buffer_bytes` | `FGBUDGET_LOG_BUFFER_BYTES` | `1048576` | 1024 to 67108864 |
| `log.store_enabled` | `FGBUDGET_LOG_STORE_ENABLED` | `false` | keeps the log in `logs.db` in the data directory |
| `log.store_days` | `FGBUDGET_LOG_STORE_DAYS` | `14` | 1 to 3650 |
| `log.store_bytes` | `FGBUDGET_LOG_STORE_BYTES` | `268435456` | 1048576 to 68719476736 |
| `notices.max_age_days` | `FGBUDGET_NOTICES_MAX_AGE_DAYS` | `30` | 1 to 3650 |
| `notices.max_count` | `FGBUDGET_NOTICES_MAX_COUNT` | `1000` | 1 to 100000 |
| `notices.retention_interval_secs` | `FGBUDGET_NOTICES_RETENTION_INTERVAL_SECS` | `3600` | 60 to 86400 |
| `auth.sign_in_max_failures` | `FGBUDGET_AUTH_SIGN_IN_MAX_FAILURES` | `5` | 1 to 100 |
| `auth.sign_in_window_secs` | `FGBUDGET_AUTH_SIGN_IN_WINDOW_SECS` | `900` | 60 to 86400 |
| `locale.currency` | `FGBUDGET_LOCALE_CURRENCY` | `USD` | three capital letters |
| `locale.currency_symbol` | `FGBUDGET_LOCALE_CURRENCY_SYMBOL` | `$` | 1 to 8 characters, no digit |
| `locale.decimal_places` | `FGBUDGET_LOCALE_DECIMAL_PLACES` | `2` | 0 to 4 |
| `locale.number_format` | `FGBUDGET_LOCALE_NUMBER_FORMAT` | `comma-dot` | one of an Actual client's five |
| `locale.first_day_of_week` | `FGBUDGET_LOCALE_FIRST_DAY_OF_WEEK` | `0` | 0 (Sunday) to 6 |
| `locale.date_format` | `FGBUDGET_LOCALE_DATE_FORMAT` | `MM/dd/yyyy` | one of an Actual client's six |
| `views.months_ahead` | `FGBUDGET_VIEWS_MONTHS_AHEAD` | `24` | 1 to 120 |
| `views.average_months` | `FGBUDGET_VIEWS_AVERAGE_MONTHS` | `6` | 1 to 24 |
| `views.report_max_months` | `FGBUDGET_VIEWS_REPORT_MAX_MONTHS` | `24` | 1 to 120 |
| `api.default_page_size` | `FGBUDGET_API_DEFAULT_PAGE_SIZE` | `50` | 1 to `api.max_page_size` |
| `api.max_page_size` | `FGBUDGET_API_MAX_PAGE_SIZE` | `500` | 1 to 5000 |
| `proposals.enabled` | `FGBUDGET_PROPOSALS_ENABLED` | `false` | |
| `proposals.expire_days` | `FGBUDGET_PROPOSALS_EXPIRE_DAYS` | `14` | 1 to 365 |
| `proposals.retention_days` | `FGBUDGET_PROPOSALS_RETENTION_DAYS` | `90` | 1 to 3650 |
| `proposals.max_pending` | `FGBUDGET_PROPOSALS_MAX_PENDING` | `200` | 1 to 5000 |
| `proposals.api_keys_may_approve` | `FGBUDGET_PROPOSALS_API_KEYS_MAY_APPROVE` | `false` | |
| `activity_log.retention_days` | `FGBUDGET_ACTIVITY_LOG_RETENTION_DAYS` | `400` | 1 to 3650 |
| `recurring.enabled` | `FGBUDGET_RECURRING_ENABLED` | `false` | |
| `recurring.history_days` | `FGBUDGET_RECURRING_HISTORY_DAYS` | `800` | 90 to 3650 |
| `recurring.min_occurrences` | `FGBUDGET_RECURRING_MIN_OCCURRENCES` | `3` | 2 to 12 |
| `recurring.date_drift_days` | `FGBUDGET_RECURRING_DATE_DRIFT_DAYS` | `4` | 0 to 10 |
| `recurring.amount_tolerance_percent` | `FGBUDGET_RECURRING_AMOUNT_TOLERANCE_PERCENT` | `15` | 0 to 100 |
| `recurring.missed_grace_days` | `FGBUDGET_RECURRING_MISSED_GRACE_DAYS` | `5` | 0 to 60 |
| `recurring.max_suggestions` | `FGBUDGET_RECURRING_MAX_SUGGESTIONS` | `100` | 1 to 1000 |
| `reference.pdf_enabled` | `FGBUDGET_REFERENCE_PDF_ENABLED` | `false` | Selectable-text PDF import when reference data is on |
| `reference.enabled` | `FGBUDGET_REFERENCE_ENABLED` | `false` | |
| `reference.max_documents` | `FGBUDGET_REFERENCE_MAX_DOCUMENTS` | `50` | 1 to 500; per budget |
| `reference.max_document_chars` | `FGBUDGET_REFERENCE_MAX_DOCUMENT_CHARS` | `100000` | 1000 to 1000000; longer text is refused |
| `reference.context_chars` | `FGBUDGET_REFERENCE_CONTEXT_CHARS` | `1500` | 0 to 8000; 0 sends no context |
| `reference.expiring_days` | `FGBUDGET_REFERENCE_EXPIRING_DAYS` | `3` | 0 to 30 |
| `reference.retention_days` | `FGBUDGET_REFERENCE_RETENTION_DAYS` | `30` | 1 to 3650 |
| `reference.job_match_days` | `FGBUDGET_REFERENCE_JOB_MATCH_DAYS` | `7` | 0 to 60 |
| `reference.job_max_transactions` | `FGBUDGET_REFERENCE_JOB_MAX_TRANSACTIONS` | `500` | 1 to 5000 |
| `reference.job_min_confidence` | `FGBUDGET_REFERENCE_JOB_MIN_CONFIDENCE` | `60` | 1 to 100 |
| `assistant.enabled` | `FGBUDGET_ASSISTANT_ENABLED` | `false` | the keys below are read only when true; needs `base_url` and `model` |
| `assistant.base_url`, `.model` | `FGBUDGET_ASSISTANT_BASE_URL`, `_MODEL` | required | https, or http on loopback, without credentials |
| `assistant.api_key_file`, `.ca_file` | `FGBUDGET_ASSISTANT_API_KEY_FILE`, `_CA_FILE` | unset | paths; the key is a secret |
| `assistant.request_timeout_secs` | `FGBUDGET_ASSISTANT_REQUEST_TIMEOUT_SECS` | `120` | 1 to 600, never above the turn timeout |
| `assistant.connect_timeout_secs` | `FGBUDGET_ASSISTANT_CONNECT_TIMEOUT_SECS` | `10` | 1 to 120 |
| `assistant.turn_timeout_secs` | `FGBUDGET_ASSISTANT_TURN_TIMEOUT_SECS` | `240` | 1 to 3600, never above `http.long_request_timeout_secs` |
| `assistant.max_tokens` | `FGBUDGET_ASSISTANT_MAX_TOKENS` | `1024` | 256 to 8192 |
| `assistant.thinking`, `.reasoning_tokens` | `FGBUDGET_ASSISTANT_THINKING`, `_REASONING_TOKENS` | `false`, `1024` | 64 to 8192 |
| `assistant.max_retries` | `FGBUDGET_ASSISTANT_MAX_RETRIES` | `1` | 0 to 5 |
| `assistant.max_tool_calls` | `FGBUDGET_ASSISTANT_MAX_TOOL_CALLS` | `8` | 1 to 32, a turn |
| `assistant.max_turns` | `FGBUDGET_ASSISTANT_MAX_TURNS` | `40` | 1 to 200, a conversation |
| `assistant.max_input_chars` | `FGBUDGET_ASSISTANT_MAX_INPUT_CHARS` | `48000` | 4000 to 400000, one model request |
| `assistant.max_message_chars` | `FGBUDGET_ASSISTANT_MAX_MESSAGE_CHARS` | `2000` | 100 to 20000, one message |
| `assistant.allow_proposals` | `FGBUDGET_ASSISTANT_ALLOW_PROPOSALS` | `false` | proposals must be on too |
| `assistant.retention_days` | `FGBUDGET_ASSISTANT_RETENTION_DAYS` | `30` | 1 to 3650 |
| `assistant.daily_turns` | `FGBUDGET_ASSISTANT_DAILY_TURNS` | `200` | 1 to 10000, a user in 24 hours |
| `assistant.concurrency` | `FGBUDGET_ASSISTANT_CONCURRENCY` | `2` | 1 to 16 turns at once |
| `mcp.enabled` | `FGBUDGET_MCP_ENABLED` | `false` | |
| `mcp.allow_writes` | `FGBUDGET_MCP_ALLOW_WRITES` | `false` | Direct writes require a user-approved MCP write grant |
| `mcp.allow_proposals` | `FGBUDGET_MCP_ALLOW_PROPOSALS` | `false` | Allow eligible credentials to file proposals |
| `mcp.oauth_client_id` | `FGBUDGET_MCP_OAUTH_CLIENT_ID` | unset | introspection client |
| `mcp.oauth_client_secret_file` | `FGBUDGET_MCP_OAUTH_CLIENT_SECRET_FILE` | unset | mounted secret |
| `mcp.consent_https_clients` | `FGBUDGET_MCP_CONSENT_HTTPS_CLIENTS` | empty | Additional public clients, each bound to one exact callback as a space-separated `client_id=https://host/path` pair |
| `mcp.consent_cli_id` | `FGBUDGET_MCP_CONSENT_CLI_ID` | unset | Registered public CLI for Budget consent |
| `mcp.consent_upstream_id` | `FGBUDGET_MCP_CONSENT_UPSTREAM_ID` | unset | Separate confidential OIDC web client |
| `mcp.consent_upstream_secret_file` | `FGBUDGET_MCP_CONSENT_UPSTREAM_SECRET_FILE` | unset | Mounted upstream client secret |
| `mcp.zitadel_project_id` | `FGBUDGET_MCP_ZITADEL_PROJECT_ID` | unset | dedicated project audience and roles |
| `mcp.calls_per_minute` | `FGBUDGET_MCP_CALLS_PER_MINUTE` | `120` | 1 to 6000, per key |
| `http.compression` | `FGBUDGET_HTTP_COMPRESSION` | `true` | |
| `http.compression_min_bytes` | `FGBUDGET_HTTP_COMPRESSION_MIN_BYTES` | `1024` | 0 to 65535 |
| `http.request_timeout_secs` | `FGBUDGET_HTTP_REQUEST_TIMEOUT_SECS` | `60` | 1 to 3600 |
| `http.long_request_timeout_secs` | `FGBUDGET_HTTP_LONG_REQUEST_TIMEOUT_SECS` | `300` | 1 to 3600, never below the request timeout |
| `http.max_json_body_bytes` | `FGBUDGET_HTTP_MAX_JSON_BODY_BYTES` | `1048576` | 1024 to 67108864 |
| `http.max_concurrent_requests` | `FGBUDGET_HTTP_MAX_CONCURRENT_REQUESTS` | `256` | 1 to 65536 |
| `http.header_read_timeout_secs` | `FGBUDGET_HTTP_HEADER_READ_TIMEOUT_SECS` | `30` | 1 to 600 |
| `http.keep_alive_timeout_secs` | `FGBUDGET_HTTP_KEEP_ALIVE_TIMEOUT_SECS` | `75` | 1 to 3600 |
| `http.max_connections` | `FGBUDGET_HTTP_MAX_CONNECTIONS` | `1024` | 1 to 65536 |
| `storage.sync_every_commit` | `FGBUDGET_STORAGE_SYNC_EVERY_COMMIT` | `true` | SQLite `synchronous=FULL`; `false` is `NORMAL` |
| `storage.cache_mib` | `FGBUDGET_STORAGE_CACHE_MIB` | `8` | 1 to 1024; page cache of each connection |
| `storage.mmap_mib` | `FGBUDGET_STORAGE_MMAP_MIB` | `0` | 0 to 4096; 0 reads without a memory map |
| `storage.busy_timeout_ms` | `FGBUDGET_STORAGE_BUSY_TIMEOUT_MS` | `5000` | 100 to 60000 |
| `storage.open_budgets` | `FGBUDGET_STORAGE_OPEN_BUDGETS` | `16` | 1 to 1024; budgets kept open between requests |
| `storage.idle_close_secs` | `FGBUDGET_STORAGE_IDLE_CLOSE_SECS` | `900` | 0 to 86400; 0 never closes an unused budget |
| `telemetry.tracing.enabled` | `FGBUDGET_TRACING_ENABLED` | `false` | the keys below are judged only when true |
| `telemetry.tracing.endpoint` | `FGBUDGET_TRACING_ENDPOINT` | unset | an https URL without credentials, query or fragment |
| `telemetry.tracing.headers_file` | `FGBUDGET_TRACING_HEADERS_FILE` | unset | a path; `fgbudget-telemetry` reads it |
| `telemetry.tracing.sample_rate` | `FGBUDGET_TRACING_SAMPLE_RATE` | `0.1` | finite, 0 to 1 |
| `telemetry.tracing.service_name` | `FGBUDGET_TRACING_SERVICE_NAME` | `fgbudget` | 1-64 of letters, digits, `.`, `_`, `-` |
| `telemetry.tracing.environment` | `FGBUDGET_TRACING_ENVIRONMENT` | `production` | the same |
| `ui.rum.enabled` | `FGBUDGET_UI_RUM_ENABLED` | `false` | the keys below are read only when true |
| `ui.rum.organization` | `FGBUDGET_UI_RUM_ORGANIZATION` | required | 1-64 of letters, digits, `_`, `-` |
| `ui.rum.client_token` | `FGBUDGET_UI_RUM_CLIENT_TOKEN` | required | 1-128 of the same |
| `ui.rum.site` | `FGBUDGET_UI_RUM_SITE` | page origin | a host with an optional port |
| `ui.rum.service` | `FGBUDGET_UI_RUM_SERVICE` | `fgbudget` | 1-64 lowercase letters, digits, `.`, `_`, `-` |
| `ui.rum.env` | `FGBUDGET_UI_RUM_ENV` | `production` | the same |
| `ui.rum.session_sample_rate` | `FGBUDGET_UI_RUM_SESSION_SAMPLE_RATE` | `100` | 0 to 100 |

The `openid` keys come together or not at all, and need `public_url`. Without them the server
starts and nobody can sign in. `read_secret_file(setting, path)` reads the client secret into a
`Secret`, which does not print. `is_https_or_loopback(url)` is the rule for every provider URL.

`dev_mode` has no flag and no variable on purpose: it lets `fgbudget-server dev-key` mint an
API key without a sign-in, so turning it on is a line someone wrote in the config file.

`default_budget` is the file fgbudget's own API addresses when a request names none, and
`timezone` (re-exported `Tz`) is the zone the server takes "today" in when it dates a change.

`actual_version` is the Actual release `GET /info` advertises. Clients compare it to the release
they track, so it moves with upstream, not with fgbudget's own version.

## Bank sync, inbox, mail and worker

`Config.bridge` holds the tables below. They have no flags: file and variable only, the
variable being `FGBUDGET_<TABLE>_<KEY>` in capitals. Every number has a range, and a value
outside it is refused by its variable's name.

| Table | What it sets | Notes |
|---|---|---|
| `worker` | `enabled` (default `false`), `poll_interval_secs`, `jitter_secs`, `concurrency`, `records_max_age_days` (default 400, 30 to 3650) | Off, nothing runs on its own. Once a day it deletes inbox items answered more than `records_max_age_days` ago; open ones stay |
| `backup` | `enabled` (default `false`), `interval_secs` (default 86400, 3600 to 2592000), `keep` (default 3, 1 to 100) | Snapshots under `<data_dir>/backups`, written by the worker, so it needs `worker.enabled`. Off, no `backups` directory exists |
| `bank_sync` | `enabled` (default `false`), `simplefin_setup_token_file`, `budget`, `links`, `key_file`, `interval_secs` (at least 3600), `manual_gap_secs`, `include_pending` (default `true`), `overlap_days`, `first_sync_days`, `match_*`, `duplicate_*`, `stale_days` (default 3, 0 to 60), `accounts_cache_secs` (default 300, 0 to 3600), `max_connections` (default 20, 1 to 100) | `enabled` needs `key_file`. The token file, `budget` (else `default_budget`) and `links` seed a connection and its account links at worker start. `first_sync_days` must fit `simplefin.max_range_days * max_windows` |
| `simplefin` | `request_timeout_secs`, `connect_timeout_secs` (default 10, 1 to 120), `accounts_timeout_secs` (default 15, 1 to 60: the linking screen's list of accounts), `max_range_days`, `max_windows`, `max_daily_requests` (default 20, 1 to 24), `max_body_bytes`, `max_redirects` (default 3, 0 to 5), `redirect_sibling_hosts` (default `true`), `protocol_version`, `ca_file` | The client's limits. A redirect of the bridge is followed to the access URL's own origin, or with `redirect_sibling_hosts` to another https host of the same parent domain. `max_daily_requests` is what one connection may send the bridge in any 24 hours and is never below `max_windows` |
| `categorizer` | `enabled` (default `false`), `base_url`, `model`, `api_key_file`, `request_timeout_secs`, `connect_timeout_secs`, `max_tokens`, `thinking` (default `false`), `reasoning_tokens` (default 1024, 64 to 8192), `max_retries`, `reply_retries`, `retry_backoff_ms` (default 500, 0 to 60000), `concurrency`, `batch_size` (default 8, 1 to 50), `batch_max_chars` (default 6000, 500 to 100000), `ca_file`, `suggest_max_items` (default 20, 1 to 100), `suggest_per_minute` (default 20, 1 to 600) | `None` unless `enabled`, which needs `base_url` and `model`. `max_tokens` is the answer's own room; with `thinking` on, `reasoning_tokens` is added to it. `request_timeout_secs` (default 120, 1 to 600) may not be above `http.long_request_timeout_secs`, the deadline of the routes that wait on the model |
| `inbox` | `sure_confidence`, `auto_apply` (default `false`), `auto_confidence`, `max_per_run` | `auto_confidence` is never below `sure_confidence` |
| `mail` | `enabled` (default `false`), `budget_file`, `address`, `match_window_days` (default 7, 0 to 60), `match_tolerance_percent` (default 0, 0 to 100), `retention_days` (default 90, 1 to 3650), `max_attempts` (default 5, 1 to 100), `max_per_run` (default 50, 1 to 500), the `s3_*` keys (prefix default `mail/`), `allowed_senders`, `require_verdicts`, `authserv_id` | Every key is read either way. `inbound` is `Some` only when `enabled` and `s3_bucket` is set, and then needs region, key id, secret key file and senders |
| `mail_ai` | `enabled` (default `false`), `base_url`, `model`, `api_key_file`, `ca_file`, `request_timeout_secs` (default 60, 1 to 600), `connect_timeout_secs` (default 10), `max_tokens` (default 1024, 256 to 4096), `thinking` (default `false`), `reasoning_tokens` (default 1024), `max_input_chars` (default 8000, 200 to 100000), `reply_retries` (default 2, 0 to 5), `max_retries` (default 1, 0 to 5) | `None` unless `enabled`, which needs `base_url` and `model`. Its own endpoint, apart from the categorizer's. `request_timeout_secs` may not be above `http.long_request_timeout_secs` |

Every feature is off until its own `enabled` (or `inbox.auto_apply`) says otherwise, and no
other key switches one on. `FGBUDGET_BANK_SYNC_LINKS` is `bank account=budget account` pairs
joined by `;`; in the file it is the table `[bank_sync.links]`.

Secrets are file paths: `bank_sync.key_file`, `bank_sync.simplefin_setup_token_file`, `categorizer.api_key_file`,
`mail.s3_secret_key_file` and `mail_ai.api_key_file`. This crate checks that a
path is not empty; the file is read by `fgbudget-worker` when the server starts. A model URL
is HTTPS, or HTTP on loopback, and carries no credentials. `mail.s3_endpoint` is an https
origin, or http to a loopback address, with nothing after the host. `FGBUDGET_MAIL_ALLOWED_SENDERS`
is comma separated; in the file it is an array.

The `[receipts]` table is retired. Its keys (`FGBUDGET_RECEIPTS_*`) still load, so a file or an
environment that sets them starts; `Config.retired` names those set, the server warns once at
start, `config check` marks them, and they change nothing. A key the table never had is refused.

`config.example.toml` at the repository root documents every key.
