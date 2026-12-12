# fgbudget-webui-money

Amounts as the UI writes and reads them. An amount is an `i64` of minor units; nothing here
touches a float.

- `Style`: how the open budget writes an amount: its currency mark, digits of fraction, one of
  an Actual client's five number formats and whether fractions are hidden. `set_style` makes it
  the one every function here uses (the app sets it from the budget's locale); until then it
  is `$`, two places and `comma-dot`.
- `amount`, `signed`, `figure`, `plain`: text for a table cell, a signed cell, a large figure
  and a form field. A negative amount carries U+2212, never a hyphen. A hidden fraction rounds
  what is shown, halves away from zero; `plain` keeps it, so an edit never loses money.
- `grouped`: a count using the current thousands separator.
- `parse`: what a person typed, to minor units, or why not. As an Actual client reads it, the
  last point or comma starts the fraction unless it is the group mark with three digits after.
- `Keypad`: the number pad's state, one key at a time, with the style's mark and places.
- `remainder`, `is_balanced`, `spread`: split arithmetic. `spread` shares an extra amount
  (shipping, tax) across lines by weight and always sums exactly.
