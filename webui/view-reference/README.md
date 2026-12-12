# fgbudget-webui-view-reference

`/reference`, `/reference/:id` and `/reference/jobs/:id`: the order lists and notes a household
keeps for categorizing (`docs/internal/REFERENCE_DATA.md`), through `ReferenceApi`.

- The summary band: how many documents are in use, the expiring, expired and done ones, and
  how many the server keeps; a note when proposals are off, since jobs need them.
- The list: search and a state filter answered by the server, and Add. Rows show the title,
  the size and the lifespan, and the state; the list grows by 50 as its end is reached.
- Add a title, editable text, lifespan and payee terms. Paste text or choose a TXT, CSV or
  TSV file. When the server enables PDF import, choosing a selectable-text PDF fills the
  same text field for review.
- One document: its state and lifespan, its size, purchase lines and passages, the pencil for
  title, lifespan and terms (a new lifespan uses it again), delete after a question, Run a job,
  its jobs, and its text, shown as text and never as markup.
- Run a job: the days, one account or all, categorized transactions too or not, the model
  where the server has one, and up to 20 rules. Every change waits as a proposal.
- One job: asked about every two seconds while it runs, then its counts, each decision and
  whether it was proposed, and a link to the inbox where its proposals wait.
- A server with reference data off says so on every page.

`words.rs`, `draft.rs` and `job_draft.rs` are pure; `tests.rs` covers them.
