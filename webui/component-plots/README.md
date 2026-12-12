# fgbudget-webui-component-plots

The charts the pages share, as inline SVG drawn with attributes only: the server's content
security policy allows no inline styles and no script but the app's own.

- `TrendPlot` draws signed monthly net spending and allocations against the same axis.
- `SpendingPlot`: one stacked bar per month. `stacked` picks the five categories that spent
  the most and sums the rest as "Other".
- `PlanPlot`: per month what was budgeted beside what was spent. A month over plan changes
  color and gets a line at the plan, so it shows without color too.
- `Sparkline`: a few months of one figure as small bars in a table row, the newest stressed.

`chart.rs` holds the geometry (axis ceiling, bar heights, slots, the top-five grouping, the
sparkline's bars) and the tests cover it. Colors and sizes are the stylesheet's (`.plot`,
`.legend`, `.spark`).

Used by `view-reports`, `view-categories`, `view-category` and `view-category-group`.
