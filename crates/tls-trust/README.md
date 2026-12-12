# fgbudget-tls-trust

Who an outbound TLS client of this server trusts. The OpenID client uses it, so a provider behind
a private certificate authority needs one setting and no change to the system store.

- `CaFile { setting, path }` names a PEM file and the setting it came from. Every error names the
  setting, never the path or the file's content.
- `roots(ca)`: the file's certificates alone when one is given, else the system trust store. One
  certificate that cannot be a trust root refuses the whole file.
- `client_config(ca)`: a rustls client configuration over those roots with the `ring` provider
  named, so the build does not depend on which rustls features other crates enable.
- `ensure_ca_file(ca)`: the startup check. A server with an unusable CA file stops with the reason.
