# fgbudget-api-keys

API keys: the format, the mint, and who a presented key is.

- `mint()`: `fgb_` and 64 hex digits (256 bits from the operating system's generator). The
  caller shows the key once and stores `hash` (SHA-256, hex) and `prefix` (the first 12
  characters).
- `is_api_key(credential)`: whether a credential is to be judged as a key. The shape grants
  nothing.
- `ApiKeys::verify(presented, client, now)`: the `Actor` a key acts for: the user who minted it,
  marked read-only when the key is. The row is found by its hash and confirmed in constant
  time. Nothing is cached, so a revoked key or a disabled user is refused by the next request.
  - `last_used_at` is written when the stored value is a minute old or more.
  - Failed attempts are counted per client address by the minute. Past 60, the rest of that
    minute's failures are `TooManyFailures` and are not logged one by one. A valid key is never
    refused by the count.
- `KeyRefusal`: `Unknown` (no such key, or its user is disabled), `Revoked`, `TooManyFailures`.

A key is never logged. A refusal logs the client address and the key's prefix.
