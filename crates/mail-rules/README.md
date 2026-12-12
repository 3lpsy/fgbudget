# fgbudget-mail-rules

How a budget's received mail is sorted. Pure: the facts of one message and the stored rules
in, the rule that takes it out. No database, no clock. `docs/internal/RECEIVED_MAIL.md` has
the design.

- `Facts`: the sender (the forwarded original's address, else From), the forwarder (the outer
  From of a forward), every recipient address and the subject, lower-cased by `Facts::new`.
- `StoredCondition` and `Actions` are the JSON a rule is kept as. `Rule::compile` checks them:
  1 to 10 conditions, values 1 to 200 characters, and a pattern that compiles within the size
  limit. A stored rule that no longer compiles is skipped by `pick`, never applied in part.
- Conditions, every comparison without regard to case: sender is, sender ends with a domain
  (the domain or one under it), forwarder is, recipient is (any of them), subject contains
  every word, subject matches a regular expression. The `regex` engine runs in linear time,
  so no pattern can stall a run.
- `pick(rules, facts)`: the first rule, in the order given, whose conditions all hold.
- `test(conditions, facts)`: which of a drafted rule's conditions hold, in order.
- Actions: ignore, or set the payee, category and account of what is made from the message,
  and choose the reader (`auto`, `patterns`, `model`).
