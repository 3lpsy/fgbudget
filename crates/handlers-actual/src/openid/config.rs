use axum::extract::State;
use fgbudget_actual_wire::{Empty, OkReply};
use fgbudget_extractors::{ActualError, ClientAddress};
use fgbudget_handlers::AppState;
use fgbudget_queries::find_owner;

use crate::error::{bad_request, query_error};
use crate::rate_limit::limited;

/// `POST /openid/config`. Public, rate limited. Upstream hands the stored provider settings,
/// client secret included, to whoever knows the server password while no owner exists. fgbudget
/// has no password and never sends its secret: upstream's two refusals are all it answers.
pub async fn post(
    State(state): State<AppState>,
    ClientAddress(client): ClientAddress,
) -> Result<axum::Json<OkReply<Empty>>, ActualError> {
    let refuse = async {
        let owner = find_owner(&state.db).await.map_err(query_error)?;
        // Upstream's own spelling of the reason.
        Err(bad_request(match owner {
            Some(_) => "already-bootstraped",
            None => "invalid-password",
        }))
    };
    limited(&state.sign_in.limiter, client, refuse).await
}
