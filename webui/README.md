# webui

The web UI: a Dioxus single-page app compiled to wasm, embedded in the server binary. One crate
per job, package `fgbudget-webui-<dir>`. Built with plain cargo and the `wasm-bindgen` CLI
(`just cargo-ui-build`); no `dx`, no Node tooling. The design and its tokens are in `design/`.

Crate names follow liftfg's: `page-*` owns the whole viewport (the sign-in gate), `view-*` is a
routed screen inside the shell, `<view>-<thing>` is a piece only that screen uses, and
`component-*` is shared. A piece moves to `component-*` the moment a second screen wants it.
`provider-*` puts state in context and `hook-*` is a custom hook.

| Crate | Job |
|---|---|
| `app` | Entry point, `index.html`, `bootstrap.js`, `assets/fg.css`; picks the backend |
| `model` | View types, the `Backend` traits (`docs/internal/API.md`) |
| `model-fixture` | `FixtureBackend`: the `Backend` traits on an invented household in memory, behind `app`'s `fixture` feature |
| `apiclient` | The `Backend` traits over HTTP: `/api/v1/`, the session cookie, the chosen budget |
| `money` | Amount parsing and formatting, the number pad's state, split arithmetic |
| `sitemap` | Paths and the places the navigation names |
| `clipboard` | Copy text, for API keys |
| `logging` | The browser console sink and opt-in monitoring (RUM), off unless the server says so |
| `provider-backend` | The backend, session (ended in every tab at once), shown month, revision and toasts in context |
| `hook-resource` | Loading through the backend, keeping the last good value |
| `component-icons` | The inline SVG icons and the brand mark |
| `component-kit` | Buttons, fields, the searchable picker, amount input, number pad, sheets, tags, states, toasts |
| `component-shell` | Sidebar, bottom tabs, top line with the month switcher, sync and people |
| `component-transactions` | Transaction rows, the add or edit sheet, merging and splitting apart |
| `component-inbox` | One inbox item as a card with its answers; one proposal as a card with what it would change |
| `component-plots` | The charts: spending by category, plan against spent, a sparkline |
| `component-categories` | The sheets that make, rename, move, hide, delete and merge categories and groups |
| `component-recurring` | What other pages show of recurring items: a category's commitments with "Budget it", a transaction's item or "Make recurring" |
| `component-mail` | What other pages show of received mail: a transaction's details and the message it came from |
| `component-budgets` | The open budget by name and the sheet that switches or adds one |
| `view-budget` | `/`: the month, its groups and categories, moving money, holds, deletes, the goal |
| `view-transactions` | `/transactions` and `/accounts/:id` |
| `view-inbox` | `/inbox`, with the proposals that wait for approval |
| `view-accounts` | `/accounts`: balances, bank connections and links, sync, reconcile, add, edit, close and reopen |
| `view-recurring` | `/recurring` and `/recurring/:id`: subscriptions and bills, what falls due, suggestions to confirm, one item and its charges |
| `view-mail` | `/mail`, `/mail/:id` and `/mail/rules`: received mail, one message and what was read of it, the rules that sort it |
| `view-reference` | `/reference`, `/reference/:id` and `/reference/jobs/:id`: reference documents, one document and its text, a job and what it proposed |
| `view-assistant` | `/assistant`: a chat that reads the budget and files proposals for approval in the inbox |
| `view-categories` | `/categories`: every group and category with its month, search, hidden rows and reordering |
| `view-category` | `/categories/:id`: one category's month, year, transactions, top payees and rules |
| `view-category-group` | `/categories/groups/:id`: one group's month, its categories, year and transactions |
| `view-reports` | `/reports`: spending by category and plan against actual |
| `view-rules` | `/rules`: the rules a page at a time, their search on the server, and the rule editor |
| `view-payees` | `/payees` |
| `view-settings` | `/settings`: people, API keys, banks, AI categorization, server status, sign out |
| `view-notifications` | `/notifications`: what went wrong in the background, with read and dismiss |
| `view-logs` | `/logs`: the server's log, for its admins: search, level, order, a range of time, a page more on scroll |
| `view-activity` | `/settings/activity`: what proposals and changes to recurring items did to the budget, for its admins: kind and person filters, a step more at the end |
| `view-more` | `/more`: the phone's way to the pages without a tab |
| `page-sign-in` | The sign-in gate, the first budget and the states before a session |
| `routes` | The route table and the frame around every route |

The bundle talks to the server it was loaded from. Built with the `fixture` feature (`just
cargo-ui-build-fixture`) it runs on an invented household in memory instead, for the journeys.

Under 900px the shell is a phone layout (bottom tabs, sheets from the bottom, 44px targets);
from 900px a sidebar and centred sheets; from 1280px the budget gains a right column.
Browser journeys over the built app live in `tests/e2e`.
