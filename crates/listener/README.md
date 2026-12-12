# fgbudget-listener

The server's accept loop, in place of `axum::serve`, which cannot bound a slow or idle client.

- `serve(listener, router, limits, stop)` serves HTTP/1 on an `axum::serve::Listener` until
  `stop` resolves. Each request carries `ConnectInfo<SocketAddr>` of its peer.
- `Limits::header_read_timeout`: a new connection that has not sent its first request's
  headers by then is closed, whether it sends nothing or a byte at a time.
- `Limits::keep_alive_timeout`: after an answer, a connection whose next request's headers
  have not arrived by then is closed. A request counts as open until its answer's last byte
  is written, so neither timeout ever cuts a request being answered, however long it takes.
- `Limits::max_connections`: connections open at once. The next is not accepted until one
  closes, so it waits in the kernel's queue rather than being refused.
- On `stop`, nothing more is accepted, connections waiting for a request are closed, and
  each open request is answered before its connection closes. `serve` returns then.

What a request may take once its headers are in (its body, the handler, the answer) is the
router's to bound: `fgbudget-router` answers 503 past the request timeouts.
