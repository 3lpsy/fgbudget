# change and query vectors

Generates `tests/vectors/changes.json` and `tests/vectors/queries.json`: actions run by upstream's
own client on new budgets, the rows it left, and what it reads back from a scripted budget.
`fgbudget-changes` must leave the same rows for the same actions, and `fgbudget-actual-queries`
must read back the same lists and figures.

JavaScript because it drives upstream's JavaScript client, the npm package `@actual-app/api`,
headless. Pinned at `26.10.0` in `package.json`. Node 22 or later.

## Run

Install outside the repository, then run the script from that directory; it loads the package
from the working directory's `node_modules`.

```sh
mkdir -p /tmp/changes-compat && cp package.json /tmp/changes-compat/
cd /tmp/changes-compat && npm install
node <repo>/tests/compat/changes/generate.js <repo>/tests/vectors/changes.json <repo>/tests/vectors/queries.json
```

No server is involved; budgets live in a temporary data directory removed at the end. The client
logs to stdout and reports failed uploads, which is expected with no server. A second run writes
the same bytes: the clock is pinned, random ids become labels and rows are sorted.

## Files

- `clock.js`: replaces `Date` so step n of a scenario runs at a fixed instant, in UTC, on one
  day. Sort orders, dates and stamps are then exact.
- `ops.js`: each step as a call of the API, or of the handler the app sends where the API has
  none (moves, rollover, covering, drag and drop). Reconciling, the parts list of a split edit
  and a part edit are composed from the app's code; their comments say where from.
- `scenarios.js`: the steps. A step names what it creates (`key`) and refers to earlier rows by
  those names; the default budget's groups and categories go by the names in `SEEDS`.
- `generate.js`: runs every scenario on a new budget and dumps eleven tables whole. Rows a step
  creates are labelled by the rules in `labelNew`, which the Rust tests mirror.
- `readback.js`: what the client reads from the queries budget, through its API and query
  language.

Two upstream behaviours shape the harness. `api.updateTransaction` and `api.deleteTransaction`
resolve before their work is written, so those steps wait for the message log to settle. And the
client only builds budget months when asked for its bounds, as the budget page does, so every
step asks first.
