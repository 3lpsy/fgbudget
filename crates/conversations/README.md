# fgbudget-conversations

The assistant's stored conversations in `server.db` (`assistant_conversations`,
`assistant_messages`). A conversation is one user's, about one budget file; nothing here
reads or changes one without that owner.

- `Conversations::new(db)`, cheap to clone.
- `start(owner, first, now)`: a new conversation titled by its first message (`title`: one
  line, 80 characters).
- `find(owner, id)`, `read(owner, id)` (with every message in order), `page(owner, after,
  limit)` (last changed first, then id, one row past `limit`), `delete(owner, id)`. A
  conversation of another user or another budget answers as one that does not exist.
- `begin_turn(owner, id, max_turns, now)`: counts a turn in one conditional update and
  answers its number, or `Full` when the conversation holds `max_turns`.
- `append(conversation_id, turn, message, now)`: one `NewMessage` (`Role::Person`,
  `Assistant` or `Tool`), bounded and `cleaned`: line breaks stay, control and invisible
  characters go. A tool step keeps its name, arguments, outcome, a one-line summary and the
  proposal it filed, never the tool's answer.
- `turns_since(user_id, since)`: the person's turns in every budget, for the daily limit.
- `prune(older_than)`: deletes conversations untouched since then, with their messages.

Deleting the budget file or the user deletes their conversations (`ON DELETE CASCADE`).
Message text is a person's or a model's: shown as text, never logged.
