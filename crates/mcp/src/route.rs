use fgbudget_route_table::{Protocol, Route, Routes};

use crate::endpoint::endpoint;

pub use fgbudget_handlers::MCP_PATH;

const TOKEN_BODY_LIMIT: usize = 16 * 1024;

/// OAuth discovery, consent and token exchange alongside the authenticated MCP endpoint.
pub fn routes() -> Vec<Route> {
    Routes::new(Protocol::Mcp)
        .public_get(crate::metadata::METADATA, crate::metadata::metadata)
        .public_get(
            "/.well-known/oauth-protected-resource",
            crate::metadata::metadata,
        )
        .public_get(
            "/.well-known/oauth-authorization-server",
            crate::consent::metadata,
        )
        .public_get("/mcp/oauth/authorize", crate::consent::authorize)
        .public_get("/authorize", crate::consent::authorize)
        .public_get("/mcp/oauth/upstream", crate::consent::callback)
        .public_get("/mcp/oauth/consent.css", crate::consent::stylesheet)
        .public_get("/mcp/oauth/consent", crate::consent::show)
        .public_post("/mcp/oauth/consent", crate::consent::decide)
        .up_to(4096)
        .public_post("/mcp/oauth/token", crate::consent::token)
        .up_to(TOKEN_BODY_LIMIT)
        .public_post("/token", crate::consent::token)
        .up_to(TOKEN_BODY_LIMIT)
        .public_post("/mcp/oauth/revoke", crate::consent::revoke)
        .up_to(4096)
        .ask(MCP_PATH, endpoint)
        .done()
}
