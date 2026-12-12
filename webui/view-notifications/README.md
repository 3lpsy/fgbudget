# fgbudget-webui-view-notifications

`/notifications`: what happened in the background, newest first, and what to do next. The
server stores the feed (`GET /api/v1/notices`), so it is the same on every device.

- One notice is a block: an unread marker, how much it matters in a word, the sentence, one
  line of where from and how often, the next step with a link to the page that fixes it, and
  its actions beneath. `advice.rs` maps every code of `crates/notices` to plain words and a
  next step; a code it does not know keeps the server's sentence.
- Notices that share a source and a code fold into one block that opens (`group.rs`).
- "Details" shows what else the server said as label and value lines (`detail.rs`).
- "All" or "Unread" narrows the list and is kept for the visit. "Mark read" clears one from
  the badge, "Mark all read" every unread one (one call each: the API has none for several).
  "Dismiss" removes one for good; the same failure coming back starts a new block.
- A press shows on its button until the server answers. A refusal is said and the block stays.
- A read-only sign-in sees the feed and no action.
- The list shows 50 and asks for 50 more on "Show more".

The unread badge beside the page's name is drawn by `component-shell` and `view-more`.
The tests cover every wording function and the folding.
