use std::cell::RefCell;

use fgbudget_webui_model::BackendError;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::envelope::{Answer, read, refused_field};
use crate::query::Query;
use crate::{ApiRequest, Method, Transport, storage};

pub(crate) type Outcome<T = ()> = Result<T, BackendError>;

pub(crate) const PREFIX: &str = "/api/v1";

/// The request envelope every body rides in.
#[derive(Serialize)]
struct Body<'a, B> {
    data: &'a B,
}

/// The server, as the pages see it. Not `Debug`: it can hold a token.
pub struct HttpBackend<T> {
    pub(crate) transport: T,
    /// A credential named in every call: a client outside a browser, which keeps no cookie.
    pub(crate) token: RefCell<Option<String>>,
    pub(crate) budget: RefCell<Option<String>>,
    /// A token this page was handed, held in memory until `session` trades it for the cookie.
    pub(crate) handover: RefCell<Option<String>>,
    /// A key offered in the address, held until the server says it is a development server.
    pub(crate) offered: RefCell<Option<String>>,
}

impl<T: Transport> HttpBackend<T> {
    /// A client with nothing remembered: no token, the actor's default budget.
    pub fn new(transport: T) -> Self {
        Self {
            transport,
            token: RefCell::new(None),
            budget: RefCell::new(None),
            handover: RefCell::new(None),
            offered: RefCell::new(None),
        }
    }

    /// A client that names this credential in every call, as one outside a browser does.
    pub fn with_token(self, token: impl Into<String>) -> Self {
        self.token.replace(Some(token.into()));
        self
    }

    /// Holds a token for `session` to trade for the session cookie, as a sign-in hands one.
    pub fn with_handover(self, token: impl Into<String>) -> Self {
        self.handover.replace(Some(token.into()));
        self
    }

    pub fn with_budget(self, id: impl Into<String>) -> Self {
        self.budget.replace(Some(id.into()));
        self
    }

    /// Holds a key for `session` to try, once the server has said it is a development server.
    pub fn with_offered(self, key: impl Into<String>) -> Self {
        self.offered.replace(Some(key.into()));
        self
    }

    /// Drops every credential this client holds: the session they named is over.
    pub(crate) fn forget_tokens(&self) {
        self.token.replace(None);
        self.handover.replace(None);
    }

    pub(crate) fn choose_budget(&self, id: Option<String>) {
        storage::set_budget(id.as_deref());
        self.budget.replace(id);
    }

    /// A path under the API's prefix that names no budget.
    pub(crate) fn plain(&self, path: &str) -> Query {
        Query::new(format!("{PREFIX}{path}"))
    }

    /// A data endpoint: it names the chosen budget, or leaves the server its default.
    pub(crate) fn scoped(&self, path: &str) -> Query {
        self.plain(path)
            .with_some("budget", self.budget.borrow().as_deref())
    }

    async fn call<R: DeserializeOwned>(
        &self,
        method: Method,
        path: Query,
        body: Option<String>,
    ) -> Outcome<Answer<R>> {
        let token = self.token.borrow().clone();
        self.call_as(method, path, body, token).await
    }

    /// One call that names `token`, or none and rides on the session cookie.
    pub(crate) async fn call_as<R: DeserializeOwned>(
        &self,
        method: Method,
        path: Query,
        body: Option<String>,
        token: Option<String>,
    ) -> Outcome<Answer<R>> {
        let request = ApiRequest {
            method,
            is_long: path.is_long,
            path: path.finish(),
            token,
            body,
        };
        self.answer(self.transport.send(request).await, method != Method::Get)
    }

    pub(crate) fn answer<R: DeserializeOwned>(
        &self,
        response: Result<crate::ApiResponse, String>,
        may_have_changed: bool,
    ) -> Outcome<Answer<R>> {
        let response = response.map_err(|_| {
            let message = if may_have_changed {
                "No response from the server. If you were saving a change, check whether it was saved before trying again."
            } else {
                "No response from the server. Check your connection and try again."
            };
            BackendError::Unavailable(message.to_owned())
        })?;
        let answer = read(response.status, &response.body);
        // The session is over wherever the refusal came from; the app returns to signed out.
        if matches!(answer, Err(BackendError::Unauthenticated)) {
            self.forget_tokens();
        }
        answer
    }

    pub(crate) fn envelope<B: Serialize>(body: &B) -> Outcome<String> {
        serde_json::to_string(&Body { data: body })
            .map_err(|_| BackendError::invalid("That could not be sent"))
    }

    pub(crate) fn required<R>(answer: Answer<R>) -> Outcome<R> {
        answer.data.ok_or_else(|| {
            BackendError::Unavailable("The server sent an empty answer. Try again".to_owned())
        })
    }

    /// A call without a body that answers one value.
    pub(crate) async fn ask<R: DeserializeOwned>(&self, method: Method, path: Query) -> Outcome<R> {
        Self::required(self.call(method, path, None).await?)
    }

    /// A read that answers one value.
    pub(crate) async fn get<R: DeserializeOwned>(&self, path: Query) -> Outcome<R> {
        self.ask(Method::Get, path).await
    }

    /// A write that answers what it made.
    pub(crate) async fn send<B: Serialize, R: DeserializeOwned>(
        &self,
        method: Method,
        path: Query,
        body: &B,
    ) -> Outcome<R> {
        let body = Self::envelope(body)?;
        Self::required(self.call(method, path, Some(body)).await?)
    }

    /// A write that answers what it made and, when it is refused over one part of the input,
    /// says which. Only a caller that shows the refusal beside that part asks this way.
    pub(crate) async fn send_naming_field<B: Serialize, R: DeserializeOwned>(
        &self,
        method: Method,
        path: Query,
        body: &B,
    ) -> Outcome<R> {
        let request = ApiRequest {
            method,
            is_long: path.is_long,
            path: path.finish(),
            token: self.token.borrow().clone(),
            body: Some(Self::envelope(body)?),
        };
        let response = self.transport.send(request).await;
        let field = response
            .as_ref()
            .ok()
            .and_then(|response| refused_field(response.status, &response.body));
        match (self.answer(response, true), field) {
            (Err(BackendError::Invalid(message)), Some(field)) => {
                Err(BackendError::InvalidField { field, message })
            }
            (answer, _) => Self::required(answer?),
        }
    }

    /// A write whose only answer is that it worked.
    pub(crate) async fn done<B: Serialize>(
        &self,
        method: Method,
        path: Query,
        body: &B,
    ) -> Outcome {
        let body = Self::envelope(body)?;
        self.call::<serde_json::Value>(method, path, Some(body))
            .await
            .map(drop)
    }

    /// A write with no body and no answer.
    pub(crate) async fn bare(&self, method: Method, path: Query) -> Outcome {
        self.call::<serde_json::Value>(method, path, None)
            .await
            .map(drop)
    }
}

impl HttpBackend<crate::FetchTransport> {
    /// The client of the page's own server, with what this browser remembers. A token in the
    /// address bar is taken out of it here, before anything can read or log the URL, and one
    /// an earlier version left in `sessionStorage` leaves it: `session` trades either for the
    /// cookie, and no token rests where script can read it again.
    pub fn from_browser() -> Self {
        let backend = Self::new(crate::FetchTransport);
        backend.budget.replace(storage::budget());
        let legacy = storage::take_legacy_token();
        let legacy = legacy.and_then(|token| crate::address::token(&token));
        backend.handover.replace(legacy);
        match crate::address::take() {
            Some(crate::Handover::SignedIn(token)) => {
                backend.handover.replace(Some(token));
            }
            Some(crate::Handover::Offered(key)) => {
                backend.offered.replace(Some(key));
            }
            None => {}
        }
        backend
    }
}
