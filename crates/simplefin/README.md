# fgbudget-simplefin

A client of the SimpleFIN protocol (versions 1 and 2) and the mapping of its transactions to a
neutral `BankTransaction`. Plain structs in and out; the worker stores them.

- `SetupToken::parse`, `Client::claim`: the one-time trade of a pasted token for an `AccessUrl`.
  Store `access.expose_secret()` at once; `ClaimRefused` means the token was already used.
- `Client::accounts(&access, &query)`: `AccountsQuery::recent()`, `::transactions(DateRange)` or
  `::balances()`, with `with_pending`, `with_accounts` and `with_version`. A range longer than
  `Limits::max_range_days` is fetched in consecutive windows and joined; `Client::request_count`
  says how many requests a read sends, for a caller that keeps a daily count.
- `AccountSet::notices()`: the server's messages for the user (`errlist` and `errors`), cleaned
  for display. They are data: an answer with notices still carries the accounts that worked.
- `Decimal`: a numeric string read exactly. `minor_units(2)` gives cents and refuses a third
  decimal place; no float is involved.
- `map_account`, `map_transaction`: to `BankTransaction`, with upstream Actual's field choices.

`Client::new` takes a `reqwest::Client`, so trust roots are the caller's. Build it with
`redirect(Policy::none())`: this crate follows redirects itself, as the bridge's guide expects
(`curl -L`), by one rule in `redirect.rs`. At most `Limits::max_redirects` hops (3) inside the request's one timeout, the
method kept, and only to the origin of the URL first asked or, over https on port 443, to
another host of the same parent domain (a bridge may claim on one host and serve on another;
the rule knows no public-suffix list, so an access URL directly under a shared suffix such as
`co.uk` would treat its neighbours as siblings;
`Limits::is_sibling_redirect_followed` off keeps to the one origin). Any other target is
`SimplefinError::RedirectElsewhere` with the host named and nothing sent there. Every redirect
is logged with its target's scheme, host, port and path, never its user part or query. Only
https URLs are accepted; the `loopback-http` feature also takes plain HTTP to a loopback
address, for a test's fake server.

`SetupToken` and `AccessUrl` print as `redacted`, and no error carries a URL or an answer's text.

## Settings for the wiring step

| Variable | Default | Field |
|---|---|---|
| `FGBUDGET_SIMPLEFIN_REQUEST_TIMEOUT_SECS` | `60` | `Limits::request_timeout` |
| `FGBUDGET_SIMPLEFIN_ACCOUNTS_TIMEOUT_SECS` | `15` | the `timeout` of `Client::accounts_within`, for the linking screen |
| `FGBUDGET_SIMPLEFIN_MAX_RANGE_DAYS` | `90` | `Limits::max_range_days` |
| `FGBUDGET_SIMPLEFIN_MAX_WINDOWS` | `8` | `Limits::max_windows` |
| `FGBUDGET_SIMPLEFIN_MAX_DAILY_REQUESTS` | `20` | `fgbudget-bank-sync`'s `Settings::max_daily_requests` |
| `FGBUDGET_SIMPLEFIN_MAX_BODY_BYTES` | `16777216` | `Limits::max_body_bytes` |
| `FGBUDGET_SIMPLEFIN_MAX_REDIRECTS` | `3` | `Limits::max_redirects` |
| `FGBUDGET_SIMPLEFIN_REDIRECT_SIBLING_HOSTS` | `true` | `Limits::is_sibling_redirect_followed` |
| `FGBUDGET_SIMPLEFIN_PROTOCOL_VERSION` | unset | `with_version`; the server's wiring sends 2 when unset |
| `FGBUDGET_SIMPLEFIN_CA_FILE` | unset | trust roots of the `reqwest::Client` |

The access URL is a secret per bank link, stored by the worker, never a setting.
