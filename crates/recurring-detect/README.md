# fgbudget-recurring-detect

Finds subscriptions and bills in a budget's history. Pure: charges in, suggestions out. No
database, no clock (the caller passes `today`), no floats; amounts are signed minor units.
`docs/internal/RECURRING.md` has the design.

- `detect(charges, today, settings)`: the suggested `Series`, best first, at most
  `max_suggestions`. The same charges in any order give the same answer.
- `detect_where(charges, today, settings, is_eligible)`: the same, where a series the caller
  rules out takes no place in that limit.
- Only payments (negative amounts) count, so refunds and income never form a series.
- Charges are grouped by payee and account, then by amount band (`amount_tolerance_percent`
  above the band's lowest amount), so two subscriptions at one payee come apart and a one-off
  purchase stays out.
- A band is a series when `min_occurrences` charges (two for yearly and twice a year) sit on one
  `Cadence` within `date_drift_days`. A gap of two or three steps counts as missed cycles.
- A band that continues another band's cadence one step after it ends is a price step: one
  series, `typical` at the latest level.
- A group with no tight band whose charges still sit on one cadence, the highest at most three
  times the lowest, is one `variable` series (a utility bill) with the median as `typical`.
- A series whose last charge is more than two steps and the drift before `today` is left out.
- A series keeps its usual day (`day_of_month`, 31 for the month's end; the day of the cycle for
  the week cadences): the most common among its charges, a tie to the latest. `next_due` is the
  occurrence on it after the one the last charge paid, so one charge off by days moves nothing.
- `Series::fingerprint()`: stable text for remembering a decision about a suggestion.
- `Series::recurrence_start()`: the day a schedule of the series starts on, `next_due`, or the
  occurrence a step before when a short month cut `next_due` below `day_of_month` (a monthly,
  quarterly or twice-a-year series on the 29th to 31st), so it stays on the month's last day.
- `Cadence::monthly_equivalent` and `Cadence::annual`: what a charge costs per month and year.

Settings are bounded on use: `min_occurrences` 2 to 12, `date_drift_days` at most 10,
`amount_tolerance_percent` at most 100. A group keeps its newest 400 charges.
