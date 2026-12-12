# fgbudget-webui-view-rules

`/rules`: the rules that file transactions as they arrive.

- The list shows each rule in words: its conditions, then what it does. A press opens it.
  It is read a page at a time and grows by 50 behind its cursor as its end is reached
  (`ListCount`, `use_paged_list`).
- A rule the server lists with `problems` (its category is gone, or another rule with the
  same conditions sets a different one) says each under its two lines, in the warning colour.
- The search box asks the server for the rules whose wording holds the text, a quarter of a
  second after the last keystroke.
- The editor: all or any of the conditions (payee, bank text, account, amount, notes, each
  with the comparisons that make sense for it), then one or more actions (set category, set
  payee, set notes, mark cleared). An edit can delete, after a second press.
- "Always" on an inbox suggestion makes a rule that shows up here.

`draft.rs` keeps a condition's operator and value sensible when its field changes; the tests
cover that and what an unfinished rule says is missing.

New rule also offers a recurring match when Recurring is enabled. A matching schedule can be
created with a cadence and first date, or edited without replacing its other conditions.
