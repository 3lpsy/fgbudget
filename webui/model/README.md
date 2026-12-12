# fgbudget-webui-model

What the pages render, and the one trait they get it through.

- `types/`: the view types, one file per subject. They are the JSON of `/api/v1/`
  (`docs/internal/API.md`); `tests/it/shapes.rs` freezes the shapes that document quotes.
  Amounts are `i64` minor units, ids are strings, `Month` travels as `YYYY-MM` and `Date` as
  `YYYY-MM-DD`. Month figures carry the names and signs of `fgbudget-actual-math`.
- `Backend`: one async method per endpoint, in one trait per section of the API under
  `backend/` (`MonthApi`, `AccountApi`, ...). `Backend` is all of them; a caller holding the
  concrete type imports the section it calls. `BackendError` sorts failures as the API does.
- `PageApi`: the lists that grow, one page per call (`Page<T>`, `PageRequest`), beside the
  older whole-list and newest-`limit` calls of each section, which stay.
- `fgbudget-webui-model-fixture` implements the trait on an invented household held in memory;
  the notes below say what it holds for each section.
- `TransactionQuery::is_match` is the list's filter rule, shared by the fixture and the tests.
- `SettingsApi::locale` is how the open budget's money and dates read; `Locale::make_current`
  hands it to `fgbudget-webui-money` and to `Date`'s words (`set_date_format`), which then
  write every amount and day that way. The fixture's bounds are `Views::default()`.
- Proposals (`ProposalApi`): the fixture holds seven that wait, one per origin; one has skipped
  rows, one keeps fewer rows than it would change, one has fallen behind the budget (its first
  approval is refused and replaces the preview) and one fails. `take_back` is the one ordinary
  call an applied proposal's `undo` stands for; `proposal_window` reads the newest that wait,
  as many as asked for, in requests no larger than a server's page.
- Recurring (`RecurringApi`): the fixture holds seven items (paused and cancelled ones, a bill
  whose price rose, one overdue, one set aside) and three suggestions; figures, flags and what
  falls due are worked out on every read by the server's rules, so a write shows in each.
- Received mail (`MailApi`): the fixture holds fourteen messages (every state and reason, two
  candidates for one, a transaction made from one that can still be undone), three rules and
  the details of two transactions. A pasted or re-read message runs the server's pipeline in
  small: rules first, a `Total` line for the amount, a match within 7 days, else made.
- Reference data (`ReferenceApi`): the fixture holds five documents (one in every state, an
  order list that ties two of this month's purchases) and one finished job. A job runs to its
  end at once: lines tie by amount within 7 days, rules decide first, a category named in the
  line stands in for the model, and one proposal per category is filed.
- Assistant (`AssistantApi`): the fixture holds one earlier conversation on Home. Its turn is
  a script: a message asking to propose or suggest files a "Pet care" category proposal (read
  only, it says it cannot); anything else reads the accounts and names the largest.
- Merging: `Transaction.merged` is absent on a transaction nothing was merged into. The fixture
  offers candidates by the server's default rule (same account and direction, amount within 20
  percent, within 5 days), merges and splits apart as the API describes, and refuses transfers.

`FixtureBackend::read_only()`, `without_budget()` and `without_features()` are the same household
through a sign-in that may only read, someone who has no budget yet, and a server with bank sync,
the worker, the model, proposals, recurring items, received mail, reference data and
the assistant all off. Disabled features return `enabled: false` on reads and `BackendError::FeatureDisabled`
on writes. In `abroad()`, the household's Actual client uses `dot-comma`, `dd.MM.yyyy` and weeks
starting on Monday. A setup token of 8 or more characters connects a bank. The bridge refuses
tokens containing `used` as spent.
The first sync starts, and the next waits, since the clock stands still.
`fgbudget-webui-apiclient` is the other `Backend`, over HTTP.
