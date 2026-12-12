use fgbudget_auth::Actor;
use fgbudget_config::{ConfigError, Kind, Source, Unit};
use fgbudget_guards::{ensure_admin, ensure_session};
use fgbudget_utils::constants::VALIDATION_INVALID_CODE;
use fgbudget_wire::{
    ServerConfigData, ServerConfigInput, ServerSettingData, SettingKind, SettingSource, SettingUnit,
};
use fgbudget_wire_meta::ApiError;

use crate::AppState;

fn ensure_admin_session(actor: &Actor) -> Result<(), ApiError> {
    ensure_admin(actor)
        .map_err(|_| ApiError::unauthorized("Only an admin may configure the server"))?;
    ensure_session(actor).map_err(|_| ApiError::unauthorized("Sign in to configure the server"))
}

/// A server started without saved settings has none to list: the answer is empty, not a refusal.
pub async fn read(state: &AppState, actor: &Actor) -> Result<ServerConfigData, ApiError> {
    ensure_admin_session(actor)?;
    let Some(manager) = state.config.clone() else {
        return Ok(ServerConfigData {
            revision: 0,
            entries: Vec::new(),
        });
    };
    let result = tokio::task::spawn_blocking(move || manager.snapshot())
        .await
        .map_err(|_| ApiError::invalid("Could not read server settings"))?;
    result
        .map(data)
        .map_err(|_| ApiError::invalid("Could not resolve server settings"))
}

pub async fn update(
    state: &AppState,
    actor: &Actor,
    input: ServerConfigInput,
) -> Result<ServerConfigData, ApiError> {
    ensure_admin_session(actor)?;
    let manager = state.config.clone();
    let manager =
        manager.ok_or_else(|| ApiError::invalid("Server configuration is unavailable"))?;
    let result = tokio::task::spawn_blocking(move || manager.update(input.revision, input.changes))
        .await
        .map_err(|_| ApiError::invalid("Could not save server settings"))?;
    result.map(data).map_err(refusal)
}

/// A refused save names the setting at fault as the error's field, so its row can show it.
fn refusal(error: ConfigError) -> ApiError {
    match error.key() {
        Some(key) => ApiError::new(key, VALIDATION_INVALID_CODE, error.to_string()),
        None => ApiError::invalid(error.to_string()),
    }
}

fn kind(kind: Kind) -> SettingKind {
    match kind {
        Kind::Switch => SettingKind::Switch,
        Kind::Integer => SettingKind::Integer,
        Kind::Decimal => SettingKind::Decimal,
        Kind::Text => SettingKind::Text,
    }
}

fn unit(unit: Unit) -> SettingUnit {
    match unit {
        Unit::Seconds => SettingUnit::Seconds,
        Unit::Milliseconds => SettingUnit::Milliseconds,
        Unit::Days => SettingUnit::Days,
        Unit::Months => SettingUnit::Months,
        Unit::Percent => SettingUnit::Percent,
        Unit::Bytes => SettingUnit::Bytes,
        Unit::Mebibytes => SettingUnit::Mebibytes,
        Unit::Characters => SettingUnit::Characters,
    }
}

fn source(source: Source) -> SettingSource {
    match source {
        Source::Default => SettingSource::Default,
        Source::File => SettingSource::File,
        Source::Saved => SettingSource::Saved,
        Source::Env => SettingSource::Env,
        Source::Flag => SettingSource::Flag,
    }
}

fn data(snapshot: fgbudget_config::SettingsSnapshot) -> ServerConfigData {
    ServerConfigData {
        revision: snapshot.revision,
        entries: snapshot
            .entries
            .into_iter()
            .map(|entry| ServerSettingData {
                key: entry.key,
                kind: kind(entry.kind),
                min: entry.bounds.as_ref().map(|bounds| bounds.low.clone()),
                max: entry.bounds.map(|bounds| bounds.high),
                unit: entry.unit.map(unit),
                editable: entry.editable,
                active_set: entry.secret.then_some(entry.active == "set"),
                next_set: entry.secret.then_some(entry.next == "set"),
                saved_set: entry.secret.then_some(entry.saved.is_some()),
                active: (!entry.secret).then_some(entry.active),
                next: (!entry.secret).then_some(entry.next),
                saved: if entry.secret { None } else { entry.saved },
                source: source(entry.source),
                secret: entry.secret,
                pending: entry.pending,
            })
            .collect(),
    }
}
