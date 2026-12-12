# fgbudget-webui-component-mail

What pages other than `/mail` show of received mail. `view-mail` has the messages and the
rules themselves.

- `TransactionMail`: inside the transaction sheet of a saved transaction, a link to the
  message it was matched to or made from, and its details: the long text beside the notes,
  read with `GET /transactions/{id}/details` and written whole with `PUT`, at most 20,000
  characters, empty removes it. A writer edits it in place and saves it on its own; a reader
  sees it. Nothing shows, and nothing is asked past `about`, while the server has received
  mail off.
