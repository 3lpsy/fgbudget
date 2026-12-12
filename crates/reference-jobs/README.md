# fgbudget-reference-jobs

A reference document run over a budget's transactions. It reads the budget under its lease,
decides categories and hands back the decisions; it writes nothing. The caller files them as
proposals. `docs/internal/REFERENCE_DATA.md` has the design.

- `entries`: every line with an ISO, named or budget-formatted day and a `12.34` amount, with an order number when the line has one. At most 5,000.
- `tie`: an order number held by exactly one transaction's notes or details ties first;
  otherwise an equal absolute amount within `job_match_days`, and only a clearly best
  candidate (`clearly_best` over payee similarity). Each entry and transaction ties once.
- `clean_rules` and `rule_category`: up to 20 rules of words and a category; the first whose
  words the entry holds decides.
- `ReferenceJobs::check`: the range (at most 366 days), the account, the rules' categories and
  `job_max_transactions`, before a job starts.
- `ReferenceJobs::run`: entries, ties, rules, then with `use_model` the inbox's
  `ask_with_reference` for what is left (the tied line, or the document's passages for an
  untied transaction whose payee holds one of its terms). A model category counts at
  `job_min_confidence`. What already has the category is counted as unchanged.
- `ReferenceJobs` also carries the settings documents are kept by, today in the configured
  zone and the `ContextSource` the inbox and the context test read.
