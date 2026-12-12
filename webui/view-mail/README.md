# fgbudget-webui-view-mail

`/mail`, `/mail/:id` and `/mail/rules`: forwarded receipts and order mail
(`docs/internal/RECEIVED_MAIL.md`), through `MailApi`.

- The summary band: what needs attention, the other states' counts and the address mail is
  forwarded to.
- The list: search and a state filter answered by the server, Select, Paste, Rules and a "..."
  menu with the mail account. Rows group under the day they came; a table from 1280px. The
  list grows by 50 behind its cursor as its end is reached (`ListCount` and `use_paged_list`).
- Select: Ignore (a toast with Undo, which restores exactly what was ignored), Run again, and
  Delete after a confirm sheet. Each action is offered only for the messages it fits.
- One message: who sent it and when, its state and why, the pencil for the edit sheet, Make
  transaction, Undo, Make a rule (its sender and subject), Run again, and Ignore, Restore and
  Delete under "...". Run again is offered while the message waits or is set aside, is busy
  until the server has read it, and says under the buttons why a run failed. Then the transactions it could be with Assign, what was read and by
  which reader, the tied transaction, the lines, the files as downloads and the text.
- The rules: in the order they are tried, each as a sentence; moves a place at a time or to
  either end; the pencil opens the sheet; delete after a question in the row. The sheet holds
  1 to 10 conditions, the actions, and a test against a recent message.
- A server with mail off says so on every page and offers nothing else.

`words.rs`, `rule_draft.rs` and `edit_draft.rs` are pure; `tests.rs` covers them.
