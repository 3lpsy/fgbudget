# Client check

Drives a running fgbudget server with upstream's own client, the npm package `@actual-app/api`
pinned at `26.10.0`, the `actual_version` the server answers as: the code the Actual apps run,
headless. It is the first thing that makes a row of `docs/internal/COMPATIBILITY.md` `verified`.
CI runs every step on every change (below). Locally, with `FGBUDGET_E2E_COMPAT_WORK=<work dir>`
set, `tests/e2e/journeys/live` also runs it on the budget the browser journey makes through the web
UI, then checks that the page shows the transaction the client added.

It is JavaScript because the client is. Node 22 or later, and `npm` with a registry it can reach.
`package-lock.json` pins the whole tree, and no package runs an install script.

## What it does

Each step is one process, as each device is one app:

1. `create`, device A: makes a budget with one account and uploads it
   (`POST /sync/upload-user-file`), then waits until the server lists it.
2. `populate`, device A: adds accounts, a category group, categories and transactions, and
   syncs them (`POST /sync/sync`).
3. `download-and-change`, device B, an empty data directory: downloads the file
   (`list-user-files`, `get-user-file-info`, `download-user-file`), checks every account,
   category and transaction against what A wrote, renames an account, adds a transaction, syncs.
4. `receive`, device A: syncs and must hold B's rename and transaction.
5. `download-again`, device C: downloads the file the server now packs from its live copy,
   checks it, syncs, and checks that the sync changed nothing.

Then fgbudget's own API and the client are set side by side on one budget that was written
through `/api/v1`, as the web UI writes it:

6. `make-api-budget`, no client: makes a budget through `/api/v1` (`seed.js`): accounts with
   starting balances, one closed, one off budget; a group and categories, one hidden; budgeted
   amounts for this month and the last; transactions, among them a split, a transfer, one
   replaced with PUT and one deleted. Skipped when the run names a budget.
7. `read-api-budget`, device D: downloads that budget and checks that the client reads what the
   API reports: accounts and balances, groups and categories in display order, every transaction
   (every page of the list; a split's parts, both sides of a transfer) and, for every month the
   client holds, `getBudgetMonth` against `GET /api/v1/months/{month}`.
8. `write-then-api-reads`, device E: the client adds one transaction and syncs; the API must
   list it as written, and the account's balance and the category's spent must have moved by
   exactly its amount.

Then recurring items, on the same budget, when the server has `[recurring] enabled` (each says
it is skipped otherwise):

9. `recurring-api-then-client`, device F: an item made through `/api/v1` from a transaction is
   the schedule the client reads (payee, account, amount, next date, monthly) and the transaction
   is linked to it; cancelled and repriced through the API, the client sees it completed at the
   new amount; deleted, the schedule is gone and the transaction unlinked.
10. `recurring-client-then-api`, device G: a schedule the client makes is an item `/api/v1`
   reads with the origin `client` and the same figures; deleted by the client, it is no longer
   listed.
11. `recurring-detected-then-client`, device H: four charges of a bill on the 1st, the latest
   posted early on last month's last day; the scan suggests it due on next month's 1st, and
   confirmed through `/api/v1` it is the schedule the client reads on that day with no
   month-end pattern, the date the client works out again from today with upstream's code.

A mismatch or an error ends the run with a non-zero status and a line naming the step. Steps 7
and 8 report every disagreement they find, one line each: the entity, the field and what each
side said. Such a line is a server bug, never something to loosen here.

## Run

A server to test against, on loopback, with a key minted for it. `dev-key` is refused unless
the config file sets `dev_mode = true` (`docs/internal/DEVELOPMENT.md`):

```sh
mkdir -p /tmp/fgbudget-compat && cd /tmp/fgbudget-compat
printf 'listen = "127.0.0.1:5006"\ndata_dir = "data"\ndev_mode = true\n[recurring]\nenabled = true\n' > config.toml
KEY="$(fgbudget-server dev-key --user compat --config config.toml)"
fgbudget-server serve --config config.toml --log-format text &
```

Then, from anywhere:

```sh
<repo>/tests/compat/client/run.sh http://127.0.0.1:5006 "$KEY" /tmp/fgbudget-compat/client
```

The third argument is the work directory: the locked npm install (made on the first run and
reused), and one `run-*` directory per run with each device's data and each step's client
log. Without it a temporary directory is made. A fourth argument is a budget's file id (the `id` of
`GET /api/v1/budgets`): steps 7 and 8 then run on that budget instead of a made one, and step 8
adds one transaction of -23.45 to it. Stop the server with `kill %1` and remove
`/tmp/fgbudget-compat` when done.

## In CI

The browser gate runs `tests/e2e/journeys/upstream_client.rs`: the exact server CI built, with
`[recurring] enabled`, and every step. It fails when a step fails, when a step skips itself, or
when the client is not the version the server's `/info` reports. A gate has no npm registry,
so the client arrives as one pinned file, the CLIENT input, which the test unpacks into the work
directory; `run.sh` then finds the install made.

That file is `pack.sh <dir>`'s output: `package-lock.json` installed through the configured
registry and archived with fixed order, owners, modes and times, so one lockfile packs the same
bytes. It lives at `binaries/vendor/actual-app-api/<version>/` in the public `binaries`
bucket, and the `compat-client` target in `.forgejo/ci.toml` pins its path, size and SHA-256.
To move the client: change `package.json`, refresh the lockfile with `npm install
--package-lock-only` and set each `resolved` host back to `https://registry.npmjs.org/`, run
`pack.sh`, upload the file it names, put the line it prints into the target and render
the workflow again (`docs/internal/CI.md`).

## Files

- `package.json`: the pinned client. `package-lock.json`: its whole tree.
- `run.sh`: installs the locked client outside the repository and runs the steps in order.
- `pack.sh`: the archive of that install CI unpacks, and its pin.
- `client.js`: the entry point and steps 1 to 5. Every name, amount and note is invented. What
  one step learned (the file id, the rows to expect) reaches the next through a state file in
  the run directory.
- `api-steps.js`: steps 6 to 8. `recurring-steps.js`: steps 9 to 11. `fgapi.js`: the `/api/v1` reader. `seed.js`: the budget step 6
  makes. `compare.js`: the comparisons. `check.js`: what a mismatch is.

## Reading a failure

- `create` never sees the upload: read `create.log`; the client reports why its upload failed.
- `download-and-change` fails to open the file: the server-packed download is the suspect, since
  after step 2 the stored blob is behind the log. PROTOCOL.md section 10 says what a download
  must contain.
- `receive` or `download-again` misses rows: the log, the trie or the live copy disagree; compare
  the server's log lines for the file id in the state file.
- `read-api-budget` disagrees: both sides read the same rows, so the reading differs. The
  API's side is `crates/actual-queries` and `crates/handlers`; the client's is upstream.
- `write-then-api-reads` misses the transaction: the client's messages did not reach the live
  copy the API reads.
