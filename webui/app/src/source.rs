//! The one place that chooses what the app talks to: the server it was loaded from, or, in a
//! bundle built with the `fixture` feature, an invented household in memory.
use fgbudget_webui_provider_backend::BackendSource;

#[cfg(not(feature = "fixture"))]
pub(crate) fn backend() -> BackendSource {
    BackendSource::new(fgbudget_webui_apiclient::HttpBackend::from_browser())
}

/// `?as=` selects a fixture scenario for journeys and previews (`SCENARIOS` lists every name).
#[cfg(feature = "fixture")]
pub(crate) fn backend() -> BackendSource {
    use fgbudget_webui_model_fixture::FixtureBackend;
    let search = viewer();
    let fixture = FixtureBackend::named(scenario(&search).unwrap_or("default"));
    BackendSource::new(fixture.with_server_version(env!("CARGO_PKG_VERSION")))
}

#[cfg(any(feature = "fixture", test))]
fn scenario(search: &str) -> Option<&str> {
    search
        .trim_start_matches('?')
        .split('&')
        .find_map(|pair| pair.strip_prefix("as="))
}

#[cfg(all(feature = "fixture", target_arch = "wasm32"))]
fn viewer() -> String {
    web_sys::window()
        .and_then(|window| window.location().search().ok())
        .unwrap_or_default()
}

#[cfg(all(feature = "fixture", not(target_arch = "wasm32")))]
fn viewer() -> String {
    String::new()
}

#[cfg(test)]
mod tests {
    use super::scenario;

    #[test]
    fn reads_as_parameter_from_query_string() {
        assert_eq!(scenario(""), None);
        assert_eq!(scenario("?as=signed-out"), Some("signed-out"));
        assert_eq!(scenario("?month=2026-11&as=empty&tab=all"), Some("empty"));
        assert_eq!(scenario("?month=2026-11"), None);
    }
}
