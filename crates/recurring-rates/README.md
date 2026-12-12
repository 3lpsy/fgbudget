# fgbudget-recurring-rates

Convert signed recurring amounts into weekly, monthly and yearly averages. A year has
52 weeks or 12 months. The input supplies the schedule's frequency, interval and signed
range. Ranges use the midpoint. Sum keeps fractional minor units until the final rounding,
including for unrelated intervals. A figure outside the signed minor-unit range is unavailable.
This crate does not generate due dates or post transactions.
