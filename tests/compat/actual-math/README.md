# actual-math vectors

Generates `tests/vectors/actual_math.json`: invented budgets built with upstream's own client, and
the month figures that client computed for them. `fgbudget-actual-math` must reproduce every one.

It is JavaScript because it drives upstream's JavaScript client, the npm package
`@actual-app/api`, which is the code the apps run, headless. Pinned at `26.10.0` in `package.json`
(it brings `@actual-app/core` 26.10.0 and a prebuilt `better-sqlite3` 13.0.3). Node 22 or later.

## Run

Install outside the repository, then run the script from that directory; it loads the package
from the working directory's `node_modules`.

```sh
mkdir -p /tmp/actual-math-compat && cp package.json /tmp/actual-math-compat/
cd /tmp/actual-math-compat && npm install
node <repo>/tests/compat/actual-math/generate.js <repo>/tests/vectors/actual_math.json
```

No server is involved: budgets live in a temporary data directory that is removed at the end. The
client logs to stdout and reports one failed upload per budget, which is expected with no server.
The output does not depend on the run: random ids are replaced by labels and rows are sorted, so
a second run writes the same bytes. `git diff` after a run shows what a new upstream version
computes differently.

## Files

- `scenarios.js`: the budgets, as ordered steps (transactions, budget amounts, rollover flags,
  holds, deletions). Add a scenario here.
- `generate.js`: runs each scenario through the public API, then prints the rows a server would
  hold (read from the budget's SQLite file) and, for every month from `2025-10` to `2026-08`, the
  API's month object plus three cells the app shows that the API leaves out (`buffered-auto`,
  `buffered-selected`, an income category's `carryover`).

Two steps go around the public API, both through the handle `init` returns: `auto-hold` sends
`budget/set-carryover` for an income category (the app's "Enable auto hold"; the API method
refuses income categories), and those extra cells are read with `get-cell`.

Budget rows after `2026-08` are left out: setting a flag writes one row for every month up to a
year past the run date. Category mappings of the default categories an import removes are left
out too.
