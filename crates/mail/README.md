# fgbudget-mail

A budget's received mail as `server.db` keeps it (`docs/internal/RECEIVED_MAIL.md`). The
intake (`fgbudget-mail-intake`) and the handlers read and write through it; reading a message
is `fgbudget-mail-read`'s and sorting one is `fgbudget-mail-rules`'s.

- `insert_message`: a new message with its text and attachments; a message id seen before
  is not kept twice.
- `find_message`, `page_messages`, `count_messages`, `messages_in_state`: the reads behind the
  pages, newest first and by cursor.
- `settle` and `set_proposal`: what became of a message (matched, made into a transaction,
  needing attention, ignored) and the proposal a rule filed for it.
- `Correction`, `set_ignored`, `delete_messages`: a person's corrections and bulk actions.
- Rules: `create_rule`, `update_rule`, `move_rule`, `delete_rule`, `list_rules` and
  `compiled_rules`, at most `MAX_RULES` per budget, kept in the order they are tried.
- `mail_account`, `set_mail_account`: where a transaction made from mail goes by default.
- Transaction details: `put_details`, `find_details`, `fill_details`, a transaction's long
  text of up to `MAX_DETAILS_CHARS` characters.
- `prune_contents`: retention drops a message's text and attachments after the configured
  days and keeps the row and what became of it.

Text from mail is untrusted: it is stored as text, bounded on the way in, and never logged.
