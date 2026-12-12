# fgbudget-webui-view-logs

`/logs`: the server's log for its admins, a page at a time by cursor
(`GET /api/v1/logs/page`). The server reads it from its log store when that is kept, where
it reaches back past a restart, else from the buffer in memory.

- One shared `Toolbar`: the search, then the level ("Everything", "Without debug detail",
  "Warnings and errors", "Errors only") and the order ("Newest first", "Oldest first"), then
  the calendar and "Refresh" at the right. Enter searches the target, the message and the fields, Escape
  clears.
- The calendar opens the range sheet (`sheet.rs`, over the component kit's `RangeSheet`): "Last hour", "Today", "Last 7 days", or
  exact ends in the viewer's time, either left open. A range shows as a chip that a press
  removes, as does the request a press on a record's request id narrows to. While a chip shows,
  the filters wrap on a phone instead of scrolling, so it stays in sight.
  Unchanged fields preserve their exact instants. Edited repeated times choose the earlier
  occurrence; skipped times move forward by the clock gap. A typed end includes its whole minute.
- Scrolling to the end reads the next page and adds it under what is shown (`use_paged_list`,
  `list.rs`). "Refresh" reads again as deep as the list is, so the place is kept.
- One record is its time, level and message, where it came from, and its fields as pieces
  that never break inside a pair. A wide screen lines the records up in columns.
- Times are the viewer's local time to the second, from the browser's offset at that moment
  (`offset.rs`), so a record or a range end across a daylight-saving change keeps its own; a
  record of another day carries its date.
- Anyone who is not an admin is told so and nothing is asked of the server.

The server drops credential-like fields before a record is kept, so this page has nothing to
hide. `words.rs` and `range.rs` hold the wording and the range arithmetic; the tests cover
both and the paging.
