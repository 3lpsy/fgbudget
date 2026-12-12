# fgbudget-actual-schedules

What an Actual schedule says, read from and written to the rule it names. Pure: JSON in,
terms out, and back. `docs/internal/RECURRING.md` has the mapping.

- `Terms::read(conditions)`: the payee, account, amount and date a schedule's rule holds, from
  the stored conditions (`description`, `acct`, `amount`, `date`). Conditions it does not know
  are kept and written back untouched.
- `Terms::write()`: the stored conditions an Actual client writes for the same schedule.
- `link_actions(schedule_id)`: the rule's one action, `link-schedule`.
- `Recurs`: a recurrence as upstream's `RecurConfig` (`frequency`, `interval`, `start`, the
  "last day of the month" pattern, the weekend rule). `Recurs::config()` writes it;
  `config_over(existing)` writes it over a client's config and keeps its weekend rule and
  unknown keys.
- `Amount::is_match(amount)`: whether a charge meets the amount condition, as upstream's rules
  decide it.
- `next_date(when, from)`: upstream's `getNextDate`: the first occurrence on or after a day,
  moved off a weekend when the recurrence says so; the last one when none is left.
- `occurrence_on_or_after(when, from)`: the first date on or after a day once moved off a weekend,
  none when the recurrence has ended; what lists and counts of bills step with.
- `unmoved(when, day)`: the occurrence a weekend rule moved onto a shown day.
- `to_repr` and `from_repr`: a day as `schedules_next_date` stores it, `20261117`.

A date condition this crate did not write (several patterns, an end after N occurrences) is
kept as found: `When::Recurs` carries the config, so its dates still come from its own rule.
