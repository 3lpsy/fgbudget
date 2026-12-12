use fgbudget_wire::CategorizerData;
use fgbudget_wire_meta::ResponseData;

use super::features::features;
use crate::AppState;

/// How categories are suggested on this server. Read-only: the settings file decides it.
pub fn handle(state: &AppState) -> ResponseData<CategorizerData> {
    let features = features(state);
    ResponseData::from_data(CategorizerData {
        enabled: features.categorizer,
        model: features.model,
        sure_confidence: features.sure_confidence,
        auto_apply: features.auto_apply,
        auto_apply_confidence: features.auto_confidence,
    })
}
