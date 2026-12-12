# fgbudget-oidc

The server as an OpenID Connect client of one provider: authorization code with PKCE (S256), as
a confidential client. It speaks HTTP and nothing else; sessions and accounts are
`fgbudget-auth`'s.

- `OidcClient::new(settings)`: builds the HTTP client and reads `openid.ca_file`
  (`fgbudget-tls-trust`), so a bad CA file stops the start. The provider is not contacted.
  `settings.timeouts` (`Timeouts`: connect 10 s, request 20 s unless configured) bound every call.
- Discovery runs at the first sign-in and is kept. The configured `issuer` may be the issuer or
  the discovery document's own URL. Every endpoint must be HTTPS, or HTTP on loopback.
- `authorization_url(state, verifier)`: the provider's sign-in page with `response_type=code`,
  scope `openid email profile`, the server's callback and the S256 challenge. No nonce, as
  upstream.
- `redeem(code, verifier, iss)`: the token request. `client_secret_basic` unless discovery rules
  it out and offers `client_secret_post`. A callback `iss` that differs from the discovered
  issuer is refused.
- `user_info(grant)`: the UserInfo request. The identity is the first claim present of
  `preferred_username`, `login`, `email`, `id`, `sub`, upstream's order.

The ID token is not read: the identity comes from UserInfo, asked with an access token that
arrived straight from the token endpoint over TLS. Redirects are not followed, answers are
bounded, and an `OidcError` names the provider's error code or a status, never the code, a
token, the secret or a body.
