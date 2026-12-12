use crate::Level;

/// Dependencies capped at warn. Below that they log every read, write and handshake, which
/// buries the server's own events.
const QUIET_TARGETS: &[&str] = &["hyper", "hyper_util", "h2", "tower", "mio"];

/// The filter for `level`. `RUST_LOG` replaces it as a whole; blank counts as unset.
pub(crate) fn directives(rust_log: Option<&str>, level: Level) -> String {
    if let Some(value) = rust_log.map(str::trim).filter(|value| !value.is_empty()) {
        return value.to_owned();
    }
    let mut directives = level.as_str().to_owned();
    // At warn and error the cap would only raise the dependencies above everything else.
    if level < Level::Warn {
        for target in QUIET_TARGETS {
            directives.push_str(&format!(",{target}=warn"));
        }
    }
    directives
}
