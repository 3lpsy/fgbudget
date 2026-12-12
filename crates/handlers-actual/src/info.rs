use axum::Json;
use axum::extract::State;
use fgbudget_actual_wire::Info;
use fgbudget_handlers::AppState;

/// `GET /info`. Public: a client reads it before it has signed in. Unverified against a client.
pub async fn get(State(state): State<AppState>) -> Json<Info> {
    Json(Info::new(&*state.actual_version))
}
