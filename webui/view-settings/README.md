# fgbudget-webui-view-settings

`/settings` uses one content column. Section links form a sticky index on desktop and a
scrollable row on mobile. Fragments such as `/settings#server` also open directly.

- People: who shares the budget and as what.
- API keys: each key's name, prefix, whether it may only read, and when it was last used.
  "New key" asks for a name and whether the key is read only (it is unless switched off),
  then shows the secret this once with a copy button. Revoke asks in the row before it acts.
- MCP lists the endpoint, authentication methods, proposal and write policies, and the signed-in person’s active OAuth grants. Each grant can be revoked after confirmation.
- Assistant, Reference Data and Received Mail show their available features. Proposals and
  Recurring show the resolved engine settings. Budget formatting shows the current budget’s preferences.
- Bank connections: each link's accounts and state; owners and admins can reconnect an expired link on Accounts. Off
  on a server without bank sync.
- AI categorization shows its enabled state, model, sure confidence, auto-apply and threshold
  as separate right-aligned values.
- AI Mail Analysis shows its independent parser model and limits, thinking, categorization
  and auto-apply settings. Unmatched messages always need review.
- Server lists enabled features. Server Status shows uptime, open budgets and log size.
  Server Jobs holds the collapsible background and current-budget jobs, from `GET /api/v1/status`.
- Activity, for admins: the way to `/settings/activity`, which lists proposals, recurring changes and tool calls.
- About: the version. Sign out.

`words.rs` and `server_words.rs` hold the lines the sections say, and the tests cover them.

## Server settings

Every server setting is a row in one section; `config/groups.rs` maps a setting to its section
by the start of its name, and General takes whatever no other section claims. A feature section
shows its own rows to everyone. An admin also gets "Show all", which lists the section's other
settings in place, and six sections of settings no feature holds (General, Sign-in, HTTP,
Storage and backups, Logging and tracing, Worker and cleanup).

The pencil in a section's title turns its rows into fields and becomes Cancel and Save. One
section is edited at a time, and Save sends its changes as one batch. The server says what each
setting is (a switch, a number with its range and unit, or text), so the page guesses nothing.
A row the environment or a flag decides carries an ENV or FLAG mark and stays text. A refused
value shows under its own row. Saved values apply after a restart: the row shows the next value
until then, and the toast says so once. Emptying a field returns the setting to its default.
Secrets are never prefilled.
