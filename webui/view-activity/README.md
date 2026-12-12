# fgbudget-webui-view-activity

`/settings/activity`: what proposals, changes to recurring items and the tools connected clients
call did to the budget, for its admins, a page at a time by cursor (`GET /api/v1/activity/page`).
Settings links to it.

- One shared `Toolbar` with two filters: the kind (each one action code: "Proposed",
  "Approved", "Rejected" and "Failed to apply" for proposals, then a recurring item added,
  changed or deleted, suggestions confirmed or dismissed, a decision on them undone, and
  "Tool used" for a call of an MCP client or the assistant) and the person ("Everyone", then
  each member by name, sent as a user id). A pick narrows at once and starts from the top.
- The list is newest first and grows a page of 50 behind its cursor as its end is reached
  (`ListCount`, `use_paged_list`). The count line under it stays
  after the last step and takes the keyboard from "Show more" when the button goes.
- One entry is who did what ("Sam approved a proposal", "Alex added a recurring item"), how
  long ago, and where it came from with the kind of change and how many rows or suggestions
  ("API key · Set category, 3 rows", "In the app · 2 suggestions"). A tool call names its
  tool and, unless it answered, how it ended ("Connected tool · Propose set category,
  refused"). A code the page has no words for is shown as it is.
- Anyone who is not an admin is told so and nothing is asked of the server, which refuses
  them too.

The log keeps ids, kinds and counts, never what a row says, so the page has nothing to hide.
`words.rs` holds the wording; the tests cover it and the paging over the fixture.
