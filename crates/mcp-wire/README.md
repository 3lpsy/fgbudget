# fgbudget-mcp-wire

MCP's JSON-RPC over one HTTP POST, pure: no server state, no HTTP types, no tools.

- `read(body, sent)`: one message and its MCP headers (`Sent`: `MCP-Protocol-Version`,
  `Mcp-Method`, `Mcp-Name`, each `Absent`, `Once` or `Unusable`). It answers
  `Incoming::Request` with the request's `Era`, `Incoming::Accepted` for a notification or a
  response (202), or the `Answer` that refuses it.
- Eras: `Modern` (`2026-07-28`) when `params._meta` names its version or the header names one
  that is not legacy; then the header must repeat the version, `Mcp-Method` the method and,
  on `tools/call`, `Mcp-Name` the tool (plain or `=?base64?...?=`), else 400 `-32020`, and
  `_meta` must carry the client's capabilities, else 400 `-32602`. `Legacy` for
  `2025-11-25`, `2025-06-18` and `2025-03-26`, by the header or, without one, `2025-03-26`.
  Any other version is 400 `-32022` with `data.supported` and `data.requested`.
- A batch, an id that is not a string or an integer, or a message that is not JSON-RPC 2.0 is
  400 (`-32600`, `-32700` for a body that is not JSON).
- `Answer::result(id, era, server, result)` adds `resultType` and the server's info to a
  modern result. `Answer::error` leaves `id` out when the message had none to read.
- `discover`, `initialize`, `tool_list`, `tool_done` and `tool_refused` shape the results;
  `codes` holds the error codes, `REFUSED` (`-32001`) for a refusal before the message.

`docs/internal/MCP.md` is the design.
