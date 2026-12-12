# fgbudget-utils

Helpers shared by every other crate. No dependencies, so it compiles for wasm.

- `constants`: the fields and codes of the error envelope fgbudget's own API answers with.
- `status_for_code`: the HTTP status a code stands for, so server and clients agree on it.
- `error_chain`: an error with every cause behind it on one line, for the one place it is logged.
- `next_request_id`: the correlation id the router gives each request.
- `is_row_id`: whether text may be the id of a budget row, the one rule the wire, the path, the
  queries and the change builders share; its length is in characters.
