# fgbudget-webui-component-kit

The design system's building blocks as typed components, over the classes of
`app/assets/fg.css`. Nothing here loads data or sets a `style` attribute.

- `button`: `Button` (primary, quiet, danger; busy, which takes no click but keeps its focus),
  `IconButton`, `Chip`.
- `form`: `Field`, `TextInput`, `DateInput` (the budget’s date format), `AmountInput` (typed amounts: Enter commits, Escape cancels),
  `Select`, `Segmented`, `Toggle`, and `Picker`: a field that opens a list under a search box,
  for categories and payees. Typing narrows it without case over names and group names, the
  best match is highlighted for Enter, arrows move, Escape closes; recently picked values come
  first (kept in the browser under `recent_name`). A panel at the top on a phone, a list
  under the field on a desktop.
- `menu`: `MoreMenu` and `MenuItem`, the "..." button and the menu it opens; a pick, Escape
  or a press beside it closes it.
- `range_sheet`: `RangeSheet`, a span asked in a sheet: optional usual spans, From and To as
  `datetime-local` or `date` fields, a slot for what else is asked, and the foot.
- `sheet`: `Sheet` (a modal dialog: bottom sheet on a phone, centered on a desktop; Tab
  stays inside it and closing hands focus back to what opened it),
  `PadAmount` and `NumberPad` for amounts entered with the thumb.
- `figure`: `Balance` (overspent reads without color), `ProgressBar` (an SVG, so no inline
  style), `Tag`.
- `toolbar`: `Toolbar`, the one row over a list: a search, filters and the actions at the
  right. A narrow screen keeps search and actions on the first row and wraps the filters;
  every control in it is one height.
- `list_end`: `ListEnd`, the end of a list that grows: in sight it asks for the next step unless
  one is on its way (`is_busy`), and again after each step that lands while it is still in
  sight; "Show more" is for a keyboard and stays mounted as steps land, so focus stays on it.
  When the last step lands it hands focus to the list's count line (`count`, an id), which each
  page keeps and has say the end.
- `list_count`: `ListCount`, that count line with the `ListEnd` under it, for a list that grows
  a page at a time (`use_paged_list` of `hook-resource`).
- `section`: `Section`, `SectionWaiting` (its title over placeholders or a failure) and
  `ConfirmRow`, which asks in the row's own place.
- `state`: `EmptyState`, `Skeleton`, `ErrorState`, `Stale`, `ToastView` (with an optional action such as Undo), `FormProblem` (a
  refusal beside a form's fields) and `OffNote` (a feature the server has switched off).
