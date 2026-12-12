use axum::extract::State;
use fgbudget_actual_wire::{Empty, OkReply};
use fgbudget_extractors::{ActualError, ClientAddress};
use fgbudget_handlers::AppState;

use crate::error::bad_request;
use crate::rate_limit::limited;

/// `POST /account/bootstrap`. Public, rate limited. There is nothing to bootstrap: the answer is
/// upstream's for a server that already is.
pub async fn post(
    State(state): State<AppState>,
    ClientAddress(client): ClientAddress,
) -> Result<axum::Json<OkReply<Empty>>, ActualError> {
    let refuse = async { Err(bad_request("already-bootstrapped")) };
    limited(&state.sign_in.limiter, client, refuse).await
}
