use dioxus::prelude::*;
use fgbudget_webui_model::{InboxCounts, Resolution};
use fgbudget_webui_provider_backend::{Api, Write};

/// Sends one answer through the card's `write`, so the card is busy until it lands and says a
/// refusal itself. The counts it carries go to the navigation's badge; `filed` runs on success.
pub(crate) fn resolve(
    api: Api,
    write: Write,
    id: String,
    resolution: Resolution,
    said: impl Into<String>,
    filed: EventHandler<()>,
) {
    let (backend, said) = (api.backend(), said.into());
    write.submit(
        async move { backend.resolve_inbox(&id, resolution).await },
        move |counts: &InboxCounts| {
            api.know_inbox_counts(*counts);
            said
        },
        filed,
    );
}
