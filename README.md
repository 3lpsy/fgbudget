# fgbudget

A household budget server written in Rust: one binary, a SQLite data directory and an embedded,
mobile-first web UI. It speaks the [Actual Budget](https://actualbudget.org/) sync protocol, so
existing Actual clients (the web app, native mobile apps) sign in and sync against it unchanged,
and it adds what a relay-only sync server cannot do: it understands the budget it stores.

Status: in use, version 0.1. `docs/internal/ARCHITECTURE.md` describes the crates and the data;
`docs/internal/COMPATIBILITY.md` says which parts of the protocol a real client has verified.

## What it does

- Sync server compatible with Actual clients: accounts, OpenID sign-in, budget files, message sync.
- A sync peer of its own: the server keeps a live copy of every budget, so its web UI, API and
  workers read and write the same data the clients see.
- API keys: a key acts as the user who minted it; a key can be minted read-only.
- Bank sync, received mail (receipts and order mail matched to transactions, a receipt's lines
  offered as a split), and transaction categorization with a local model, run by a worker in the
  same binary.
- Budgets, categories and sharing declared in a file and reconciled at start.

## Layout

- `crates/<dir>`: package `fgbudget-<dir>`, one job each.
- `webui/<dir>`: the wasm web UI, package `fgbudget-webui-<dir>`.
- `docs/internal/`: `ARCHITECTURE.md` (crates and data), `COMPATIBILITY.md` (the protocol surface
  and what is verified), `DEVELOPMENT.md` (build and test), `CI.md` (jobs and release).

## Relation to Actual

fgbudget is a reimplementation, not a patch set: no upstream code is included. The budget file
keeps upstream's schema so upstream clients can open it. Actual Budget is MIT licensed.
