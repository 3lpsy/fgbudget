# fgbudget-assistant-routes

The assistant's routes under `/api/v1/assistant` (`docs/internal/ASSISTANT.md`): the turn
loop of `fgbudget-assistant`, run on the server as the caller, through the same tools the
MCP server offers (`fgbudget-tools`), with the caller's conversations in
`fgbudget-conversations`.

- `GET /assistant`: on or off, whether the caller's chat may propose, the model and limits.
- `GET /assistant/conversations/page`, `GET` and `DELETE /assistant/conversations/{id}`:
  the caller's own conversations in the budget, never another user's, an administrator's
  request included. Another's id answers 404, as a missing one does.
- `POST /assistant/conversations` (201) and `POST /assistant/conversations/{id}/turns`: one
  message and its turn. Refused before anything is stored: off (409 `feature-disabled`),
  too long (400), the person's turn still running or the server at `concurrency` (429
  `busy`), `daily_turns` used (429 `rate-limited`), the conversation full (409).
- The model sees the tools the caller is offered, less `list_budgets`, each without its
  `budget` argument: the server sets the conversation's budget over whatever the model
  writes. A proposal a tool files names the person, origin `assistant` and the
  conversation as `origin_ref`; it waits on the Proposals page.
- Each step is stored as it ends; a turn's answer, or the words that stand for one, closes
  it. The log line `assistant turn` holds ids, counts and the outcome, never a message.
