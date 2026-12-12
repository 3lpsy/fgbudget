use axum::handler::Handler;
use axum::http::Method;
use axum::routing::{MethodRouter, delete, get, patch, post, put};
use fgbudget_extractors::Access;
use fgbudget_handlers::AppState;

/// Whose paths and error shapes a route follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// An Actual client's route: at the root, with or without a trailing slash, as Express
    /// serves it.
    Actual,
    /// fgbudget's own API, under its prefix.
    Api,
    /// The MCP endpoint at the root: an API key only, JSON-RPC errors.
    Mcp,
}

/// How long a route may take before the router answers for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// An answer from the database: `http.request_timeout_secs`.
    #[default]
    Quick,
    /// A budget file, a batch of sync messages or a wait on a bank's bridge:
    /// `http.long_request_timeout_secs`.
    Long,
}

/// One route: its method, its path, who may call it and what answers it.
pub struct Route {
    pub method: Method,
    pub path: &'static str,
    pub protocol: Protocol,
    /// `None` is a public route, which `COMPATIBILITY.md` must list as one. Anything else is
    /// authenticated before its handler runs, and a read-only key passes only `Access::Read`
    /// and `Access::Ask`.
    pub access: Option<Access>,
    /// The largest body the route reads, where it is not the router's default: the two
    /// routes that take a raw body, a sync request and a budget file.
    pub body_limit: Option<usize>,
    /// Which of the two request timeouts bounds the route.
    pub pace: Pace,
    pub handler: MethodRouter<AppState>,
}

/// Starts one resource's routes. The method is stated once, by the function that adds the
/// route, so the table cannot name one method and serve another.
pub struct Routes {
    protocol: Protocol,
    routes: Vec<Route>,
}

impl Routes {
    pub fn new(protocol: Protocol) -> Self {
        Self {
            protocol,
            routes: Vec::new(),
        }
    }

    fn add(
        mut self,
        method: Method,
        path: &'static str,
        access: Option<Access>,
        handler: MethodRouter<AppState>,
    ) -> Self {
        self.routes.push(Route {
            method,
            path,
            protocol: self.protocol,
            access,
            body_limit: None,
            pace: Pace::Quick,
            handler,
        });
        self
    }

    /// Raises the body limit of the route just added. Its handler reads the body itself.
    pub fn up_to(mut self, bytes: usize) -> Self {
        if let Some(route) = self.routes.last_mut() {
            route.body_limit = Some(bytes);
        }
        self
    }

    /// Gives the route just added the long timeout: it carries a file or waits on a bank.
    pub fn long(mut self) -> Self {
        if let Some(route) = self.routes.last_mut() {
            route.pace = Pace::Long;
        }
        self
    }

    /// A GET without authentication.
    pub fn public_get<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::GET, path, None, get(handler))
    }

    /// A POST without authentication: a step of signing in.
    pub fn public_post<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::POST, path, None, post(handler))
    }

    /// A GET that only reads: the one kind of route a read-only key may call.
    pub fn read<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::GET, path, Some(Access::Read), get(handler))
    }

    /// A POST that asks a question and changes no budget: a read-only key may send it, and
    /// the handler keeps its side effects from one.
    pub fn ask<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::POST, path, Some(Access::Ask), post(handler))
    }

    pub fn post<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::POST, path, Some(Access::Write), post(handler))
    }

    pub fn put<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::PUT, path, Some(Access::Write), put(handler))
    }

    pub fn patch<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::PATCH, path, Some(Access::Write), patch(handler))
    }

    pub fn delete<H, T>(self, path: &'static str, handler: H) -> Self
    where
        H: Handler<T, AppState>,
        T: 'static,
    {
        self.add(Method::DELETE, path, Some(Access::Write), delete(handler))
    }

    pub fn done(self) -> Vec<Route> {
        self.routes
    }
}
