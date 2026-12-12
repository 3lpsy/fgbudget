# sync-core vectors

Generates `tests/vectors/sync_apply.json`: message sequences applied by upstream's own client
code, and the database each one leaves. `fgbudget-sync-core` must reproduce every one.

It is JavaScript because it runs upstream's TypeScript modules unmodified, from a clone of
`actualbudget/actual` at `v26.10.0`: `receiveMessages`, `applyMessages` and `sendMessages` of
`packages/loot-core/src/server/sync/index.ts`, `@actual-app/crdt` and the desktop SQLite backend.
Node 22 strips the types; `hooks.mjs` resolves upstream's import aliases.

## Run

The modules need `better-sqlite3`, `uuid`, `murmurhash` and `@bufbuild/protobuf`. The install the
actual-math harness makes has them all (`tests/compat/actual-math/README.md`); run from that
directory, with `ACTUAL_SOURCE` naming the clone:

```sh
cd /tmp/actual-math-compat
ACTUAL_SOURCE=<clone> node <repo>/tests/compat/sync-core/generate.mjs \
  <repo>/tests/vectors/budget_schema.json <repo>/tests/vectors/sync_apply.json
```

Each scenario starts from the migrated schema in `budget_schema.json`, in memory. Wall time is
set per step, so a second run writes the same bytes.

## Files

- `scenarios.mjs`: the message sequences and local changes. Add a scenario here. Invented data.
- `generate.mjs`: runs each scenario and reads back the touched rows, `messages_crdt`,
  `messages_pending` and the stored clock. A scenario marked `same_state_as` must already equal
  its twin in upstream, or the run fails.
- `hooks.mjs`: the resolve hook, and which modules are stand-ins.
- `stubs/`: stand-ins for the modules around the sync path. `db.mjs` is `#server/db` as calls
  into upstream's SQLite backend, with `insert`, `update` and `delete_` building one message per
  field as upstream's do. `prefs.mjs` records what would be written to `metadata.json`.
  `noop.mjs` covers what the apply path imports and never calls.
