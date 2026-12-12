use async_trait::async_trait;
use fgbudget_webui_model::{About, BackendError, Clock, Session, SessionApi, SignIn};

use crate::client::{HttpBackend, Outcome};
use crate::{Method, Transport};

/// What the person reads when the server will not set the cookie for this page.
const NOT_THIS_PAGE: &str = "The server would not start a session for this page. Its public \
     URL may not be the address this page was opened at";

/// Unix seconds and the viewer's offset from UTC, from the browser.
#[cfg(target_arch = "wasm32")]
fn wall_time() -> (i64, i64) {
    let date = js_sys::Date::new_0();
    // Milliseconds and minutes as floats; both are far inside what an i64 holds.
    let now = (date.get_time() / 1_000.0) as i64;
    (now, -(date.get_timezone_offset() as i64) * 60)
}

/// The host build runs tests only; it reads the system clock as UTC.
#[cfg(not(target_arch = "wasm32"))]
fn wall_time() -> (i64, i64) {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = since.map(|elapsed| elapsed.as_secs()).unwrap_or_default();
    (i64::try_from(now).unwrap_or_default(), 0)
}

impl<T: Transport> HttpBackend<T> {
    /// A key from the address is tried only on a server that says it is a development server.
    async fn consider_offered_key(&self) {
        let Some(key) = self.offered.take() else {
            return;
        };
        let about: Outcome<About> = self.get(self.plain("/about")).await;
        if about.is_ok_and(|about| about.dev_mode) {
            self.handover.replace(Some(key));
        }
    }

    /// Trades a token this page was handed for the session cookie, once. The token is named
    /// in this one call and then dropped: every later call rides on the cookie.
    async fn trade_handover(&self) -> Outcome {
        let Some(token) = self.handover.borrow().clone() else {
            return Ok(());
        };
        let path = self.plain("/session/cookie");
        let traded = self
            .call_as::<serde_json::Value>(Method::Post, path, None, Some(token))
            .await;
        match traded {
            // The server never judged it: it is kept in memory for the next try.
            Err(BackendError::Unavailable(why)) => Err(BackendError::Unavailable(why)),
            Err(BackendError::Forbidden) => {
                self.handover.replace(None);
                Err(BackendError::Unavailable(NOT_THIS_PAGE.to_owned()))
            }
            // Traded or refused, it has no further use: the session question says which,
            // and a cookie another tab was given still answers it.
            _ => {
                self.handover.replace(None);
                Ok(())
            }
        }
    }
}

#[async_trait(?Send)]
impl<T: Transport> SessionApi for HttpBackend<T> {
    fn clock(&self) -> Clock {
        let (now, offset) = wall_time();
        Clock::at(now, offset)
    }

    async fn session(&self) -> Outcome<Session> {
        self.consider_offered_key().await;
        self.trade_handover().await?;
        let mut session: Session = self.get(self.plain("/session")).await?;
        // The open budget: the one this browser chose while it still exists, else the
        // server's default, else the first the person may open.
        let chosen = self.budget.borrow().clone();
        // The default's listed entry says who may manage it; the short `budget` does not.
        let default = session.budget.as_ref().map(|default| {
            let listed = session
                .budgets
                .iter()
                .find(|budget| budget.id == default.id);
            listed.unwrap_or(default)
        });
        let open = session
            .budgets
            .iter()
            .find(|budget| Some(&budget.id) == chosen.as_ref())
            .or(default)
            .or(session.budgets.first())
            .cloned();
        if open.as_ref().map(|budget| &budget.id) != chosen.as_ref() {
            self.choose_budget(open.as_ref().map(|budget| budget.id.clone()));
        }
        session.budget = open;
        Ok(session)
    }

    async fn start_sign_in(&self) -> Outcome<SignIn> {
        let sign_in = self.ask(Method::Post, self.plain("/sign-in")).await?;
        // The browser is about to leave for the provider: note the page to come back to.
        crate::address::remember_return();
        Ok(sign_in)
    }

    async fn sign_out(&self) -> Outcome {
        let ended = self.bare(Method::Post, self.plain("/sign-out")).await;
        // Signed out here whatever the server said: no token may outlive the button.
        self.forget_tokens();
        ended
    }
}
