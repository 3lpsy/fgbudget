# fgbudget-bridge-fixtures

Test support shared by `fgbudget-bank-sync`, `fgbudget-inbox`, `fgbudget-mail-intake` and
`fgbudget-worker`. It is a dev-dependency only: nothing the server ships links it.

- `Home`: a server's data on a temporary directory. The database is migrated, one budget
  (`FILE`) is uploaded through the registry as a client would upload it, and it has one
  account (`ACCOUNT`) and two categories of its own (`FOOD`, `PETS`). `enter` adds a transaction by
  hand, `transactions` reads them back, `rule_count` counts the rules.
- `FakeBank`: a SimpleFIN bridge on loopback. `token()` is a setup token that can be claimed
  once; `set_accounts`, `set_errors` and `fail` decide what `/accounts` answers, and `stall` makes
  it wait first, for a caller that times out.
  `bank_account` is an account of Harbor Credit Union, `bank_account_at` one of a named
  institution, for a connection that reaches two.
- `FakeModel`: a chat completions endpoint that answers by the request's schema name
  (`category_choice`, `receipt_split`, `mail_reading`); `fail` and `fail_containing` make all
  requests, or those holding a text, answer a status, `garble` and `truncate` spoil the next
  replies, and `stall` makes every request wait, for a client that times out.
  A question about several transactions (`category_choices`) with no reply of its own gets the
  `category_choice` reply once per id.
- `FakeChat`: a chat completions endpoint that answers a script for the assistant: `says` a
  text or `calls` a tool, one reply per request, then 503. `requests` keeps every body.
- `FakeS3`: a path-style bucket with list, get, copy and delete; `fail`, `fail_gets` and
  `fail_key` break all of it, every read, or one key's read.
- `receipt_mail`: a forwarded receipt with passing verdicts, as the bucket would hold it.

A test that talks to `FakeBank` enables `fgbudget-simplefin`'s `loopback-http` feature in
its own dev-dependencies; this crate does not, so no build of the server gets it.

Everything here is invented: banks, payees, addresses, keys and amounts.
