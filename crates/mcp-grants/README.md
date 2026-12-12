# fgbudget-mcp-grants

Budget's authorization-code grants for registered public MCP clients. Each grant binds
a verified upstream subject, an enabled Budget user, a client, a resource and the user's
permission and expiry choices. The HTTP endpoints are in fgbudget-mcp.

A public client's code, access token and refresh token are separate secrets. The database
holds their digests and sealed upstream credentials. The matching downstream secret opens
its own row. Code redemption checks S256 and the exact client callback. Refresh rotates
credentials without extending consent. A reused code or refresh token revokes its grant.
