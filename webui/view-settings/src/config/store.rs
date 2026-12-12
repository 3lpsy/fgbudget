use dioxus::prelude::*;
use fgbudget_webui_hook_resource::{BackendResource, ResourceState, use_backend_resource};
use fgbudget_webui_model::ServerConfigData;
use fgbudget_webui_provider_backend::use_api;

use super::Group;

/// The server's settings, fetched once for every section, and the one section being edited.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct ConfigStore {
    /// `None` for someone who is not an admin: the server keeps its settings from them.
    pub resource: BackendResource<Option<ServerConfigData>>,
    pub editing: Signal<Option<Group>>,
}

impl ConfigStore {
    /// The settings, once they are here. Empty while they load, when they failed, or for a
    /// non-admin, so a section then shows its own rows and offers no edit.
    pub(crate) fn loaded(self) -> Option<ServerConfigData> {
        match self.resource.state() {
            ResourceState::Ready(config) => config,
            _ => None,
        }
    }
}

pub(crate) fn use_config() -> ConfigStore {
    use_context()
}

pub(crate) fn use_config_provider() {
    let api = use_api();
    let resource = use_backend_resource(move |backend| {
        let is_admin = api.is_admin();
        async move {
            if is_admin {
                backend.server_config().await.map(Some)
            } else {
                Ok(None)
            }
        }
    });
    let editing = use_signal(|| None);
    use_context_provider(|| ConfigStore { resource, editing });
}
