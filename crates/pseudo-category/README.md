# fgbudget-pseudo-category

The categories fgbudget shows and sums but no budget file stores. One definition for the
server and the web UI, with no dependencies.

- `PseudoCategory::Uncategorized`: spending no category holds yet. Its `id()`,
  `fgbudget:uncategorized`, is what API and MCP answers carry beside `pseudo: true`; the prefix
  keeps it apart from every id an Actual client writes. `from_id` reads it back.
- `PseudoCategory::named(name)` and `is_reserved_name(name)`: whether a stored category or
  group of that name would be mistaken for one, case and surrounding whitespace aside, in both
  spellings. `is_free_name(name, current)` is the rule every form applies: a row keeps the
  name it has, and takes no other reserved spelling. `fgbudget-changes`, declared files and
  the web UI refuse such a name; a file that already holds one, written by an Actual client,
  is left as it is.

Nothing here reads or writes a budget. What Uncategorized adds up is
`fgbudget_actual_queries::uncategorized_month_sums`.
