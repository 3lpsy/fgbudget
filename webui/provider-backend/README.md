# fgbudget-webui-provider-backend

The backend every page talks to and what the app shares around it.

- `BackendProvider { source }` holds the `Backend` (a `BackendSource`) and provides `Api`. `use_api()` reads it.
- `Api::backend()` is the `Rc<dyn Backend>`; `session()` is `Checking`, `SignedOut`,
  `SignedIn` or `Unreachable`.
- `Api::run(work, then)` and `Api::act(done, work)` carry out a write. They finish even when
  the sheet that asked has closed, bump `revision()` so every `use_backend_resource` loads
  again, and send a failure to `handle_error`: signed out shows the sign-in page, a feature
  the server has switched off is a plain notice, anything else is an error toast.
- `use_write()` is one form's write: `submit(work, said, ondone)` keeps the form open and
  busy until the server answers, closes it on success and leaves a refusal in `problem()`
  with everything typed still there. `on_conflict(words)` says what a 409 means for that
  write in place of the server's words.
- Coming back to the page (window focus, or its tab shown again) bumps `revision()` too, so
  what another client changed shows without a reload.
- `sign_out()` signs out every tab of the browser: it writes the time to the `localStorage`
  key `fgbudget.signed-out`, and each tab that hears the `storage` event shows the sign-in page.
- `know_inbox_counts(counts)` keeps the counts an inbox answer carried; `known_inbox_counts()`
  hands them to the shell's badge until the next write, so it asks for none.
- `look_for_proposals(backend)` reads how many proposals wait, only on a server that has them
  switched on; `know_proposals(pending)` keeps the count a decision answered and
  `proposals_waiting()` hands it to the badge and the inbox's chip (`None` when off).
- `is_writer()` is false for a sign-in that may only read; `read_only_reason()` is the short
  line a switched-off control shows. `is_ended()` tells the gate a session just ended.
- `is_manager()` is true when the open budget's banks are this person's to manage.
- `sync_asked()` says a bank sync was asked for; the shell spends the looks it is owed with
  `take_sync_look()`, and `sync_looks()` lets a page draw while they last.
- `open_budget(id)` waits for a fresh session before exposing budget controls. If the refresh
  fails, the session gate retries the selected budget. A stale response cannot reopen a signed-out view.
- `month()` is the month the budget shows; it survives a visit to another page.
- `toasts()`: one confirmation or failure at a time, gone after a few seconds.
