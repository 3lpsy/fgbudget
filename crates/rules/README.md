# fgbudget-rules

Actual Budget's transaction rules: read the `rules` table's JSON, decide whether a rule matches a
transaction, order a rule set and apply it. Pure: rows and plain structs in, changed transactions
out. No database, no clock, no async.

`docs/internal/PROTOCOL.md` section 17 is the specification; section 16 lists what differs.

## Use

```rust
let rules = RuleSet::from_rows(&rows, &mappings);   // rows of `rules`, the id mapping tables
let outcome = rules.run(&transaction, &mut world)?; // what import and manual entry run
```

- `RuleSpec::parse` and `to_row` read and write a row with every condition and action kept as
  stored, so a rule from a newer client survives a round trip, unknown keys and operators included.
- `PlainCondition::read`, `PlainAction::read` and `RuleSpec::is_plain` give the plain form the
  rules API shows and edits, so the API and the inbox agree on which rules they may change.
- `Rule` is a row made ready to run. One that upstream's constructor would refuse is kept with
  its reason (`invalid_reason`), matches nothing and does nothing.
- `rank` orders rules as upstream runs them: stage, then specificity score, then id.
- `World` carries the lookups a run needs (payee names, category groups, off-budget accounts,
  schedules) and collects the payees a rule creates. The caller stores them.
- `apply_actions` applies actions by hand, without conditions.

## Not evaluated

A `set` action with a Handlebars template or a formula, and a `formula` split, are left out of
the result and reported in `Outcome::skipped`. Upstream marks both features experimental.

## Patterns

`matches` patterns are JavaScript regular expressions. They are rewritten for the `regex` crate
so that classes, escapes and errors mean what they mean in JavaScript, and compiled under
`PATTERN_MAX_BYTES` and `PATTERN_SIZE_LIMIT`. A pattern over a limit, one JavaScript rejects, and
one that needs look-around, a back-reference or an octal escape all match nothing.

## Layout

- `model/`: the stored row and its JSON, untouched.
- `compile/`: validation into `Condition` and `Action`; `pattern/` is the JavaScript reader.
- `eval/`, `rank/`, `recur/`: matching, ordering, recurring dates.
- `apply/`: actions, splits, and the run over a rule set.

## Tests

`tests/vectors/rules.json`: `machine` was produced by upstream's released client and by Node,
`ported` is upstream's own test cases as data. The generator is in `tests/compat/rules-import/`.
