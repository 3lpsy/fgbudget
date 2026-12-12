# fgbudget-handlers-reference

Reference data: what `/reference` answers. A document (`post`, `patch`, `delete`, PDF import in
`pdf`) is used by jobs (`start`, `job`), whose decisions become proposals.

- Reads: `get`, `page`, `summary`, `context`.
- Changes are a signed-in person's or a consented MCP budget writer's.
- `start` begins a job, one at a time per budget, and its run continues after the reply as its
  own trace. The run files one proposal per category through `AppState::filing`, so proposals
  must be on; a run that ends unrecorded is marked interrupted.
