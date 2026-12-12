# rules and import vectors

Generates `tests/vectors/rules.json` and `tests/vectors/import.json`: upstream's own answers for
the rules engine and for import reconciliation. `fgbudget-rules` and `fgbudget-import` must
reproduce every one.

It is JavaScript because it drives upstream's JavaScript: the published client `@actual-app/api`
(pinned at `26.10.0` in `package.json`), one module of a reference clone of
`actualbudget/actual` at `v26.10.0`, and Node's own `RegExp` and `sort`. Node 22.18 or later.

## Run

Install outside the repository and run from that directory; the scripts load the client from the
working directory's `node_modules`. `<work>` is any empty scratch directory.

```sh
mkdir -p /tmp/rules-import-compat && cp package.json /tmp/rules-import-compat/
cd /tmp/rules-import-compat && npm install
here=<repo>/tests/compat/rules-import
node $here/gen-rules.mjs <work>/rules-data <work>/rules-machine.json
node $here/gen-regex.mjs <work>/regex.json
node $here/merge-rules.mjs <work>/rules-machine.json <work>/regex.json <repo>/tests/vectors/rules.json
node $here/gen-import.mjs <work>/import-data <upstream clone> <work>/import-machine.json
node $here/merge-import.mjs <work>/import-machine.json <repo>/tests/vectors/import.json
```

No server is involved: each budget lives in the data directory given, which is emptied first.
`import.json` comes out the same byte for byte on a second run: ids the client mints are replaced
by labels. `rules.json` keeps the random ids of the accounts, payees, categories and schedules its
budget is built from, so a second run differs in those ids and nothing else.

## Files

- `lib.mjs`: opens an offline budget through the client and labels minted ids.
- `gen-rules.mjs`: rule sets and transactions through the client's `rules-run` handler
  (`runRules`), and recurring-date conditions day by day. `rules-ported.json`: the cases of
  upstream's `rules/index.test.ts` and `transaction-rules.test.ts`, written as data by hand.
- `gen-regex.mjs`: `new RegExp(pattern).test(text)` for the patterns `matches` must read the
  way JavaScript does, and for the ones fgbudget refuses.
- `gen-import.mjs` with `import-scenarios.mjs`: each scenario's account is built, imported
  through the client's `transactions-import` handler (`reconcileTransactions`), and read back.
  Also upstream's `title` module, imported as it is through `ts-hook.mjs`, and V8's sort
  with upstream's comparator.
- `import-ported.mjs`: the cases of upstream's `accounts/sync.test.ts`, and the cases derived
  by hand for options the handler does not pass on and for fgbudget's manual-match pass.
- `merge-rules.mjs`, `merge-import.mjs`: assemble the two vector files.

Each incoming row of an import scenario carries a `sort_order`. Upstream keeps it on the row and
never matches on it, which is how the generator tells which row was added and which matched.
