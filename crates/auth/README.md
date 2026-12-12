# fgbudget-auth

Who a request acts for, and how a person becomes that.

- `Actor`: the user of a request with their role, and `Via`: a session (with when it ends)
  or an API key. `is_read_only()` is true only for a key minted read-only.
- `Sessions::create(user, provider_expiry, now)`: a new session token, 256 random bits as hex.
  Only its SHA-256 is stored. Expiry follows upstream's `token_expiration` for OpenID: `never`,
  `openid-provider` (when the provider's access token ends, never if it does not say) or a
  number of seconds. `Sessions::find(token, now)` answers the `Actor`, `SessionRefusal::Expired`
  at or past the end, and `NotFound` for an unknown token or a disabled user.
- `begin_sign_in` and `take_sign_in`: the `state`, PKCE verifier and return URL of a sign-in on
  its way through the provider. Five minutes, taken once.
- `admit(db, mode, identity)`: the user-creation policy. The first identity ever is the owner
  with role `ADMIN`; after that `manual` admits only an enabled user an admin created, `login`
  creates a `BASIC` user for a new identity. A disabled user is never admitted.
- `PublicUrl`: the server's public origin. `callback()` is the OpenID redirect URI;
  `is_valid_return_url(url)` is upstream's rule: the host is the server's or `localhost`.
  `is_https()` says whether a cookie can be marked `Secure`.
- `FailureLimiter`: attempts per client address in fixed windows. `FailureLimiter::sign_in()` is
  upstream's 5 failures per 15 minutes; successes are never counted or refused by it.
  `FailureLimiter::sign_in_starts()` counts every sign-in start, 30 per 15 minutes, since each
  holds a pending sign-in until it ends.
- `CallLimiter::per_minute(n)`: calls per API key in fixed one-minute windows
  (`is_allowed(key_id, now)`), the MCP endpoint's `mcp.calls_per_minute`.
- `ClientAddressHeader`: the address a front on loopback names for the client; the header is
  never read from any other peer.

Nothing here knows HTTP shapes: `handlers` and `extractors` turn a refusal into a body.
