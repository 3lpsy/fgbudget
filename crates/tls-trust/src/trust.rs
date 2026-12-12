use std::path::Path;
use std::sync::Arc;

use rustls::pki_types::CertificateDer;
use rustls::pki_types::pem::{self, PemObject};
use rustls::{ClientConfig, RootCertStore};

/// A PEM file of trust roots and the setting that names it, for error messages.
#[derive(Debug, Clone, Copy)]
pub struct CaFile<'a> {
    pub setting: &'static str,
    pub path: &'a Path,
}

/// Why the trust roots could not be built. Names the setting, never its value.
#[derive(Debug, thiserror::Error)]
pub enum TrustError {
    #[error("could not read {0}")]
    Unreadable(&'static str),
    #[error("{0} is not valid PEM")]
    NotPem(&'static str),
    #[error("{0} holds no certificate")]
    NoCertificate(&'static str),
    #[error("{0} holds a certificate that cannot be a trust root: {1}")]
    BadCertificate(&'static str, rustls::Error),
    #[error("no usable certificate authority in the system trust store")]
    NoSystemRoots,
    #[error("TLS setup: {0}")]
    Tls(#[from] rustls::Error),
}

/// Checks a configured CA file, so a server with an unusable one stops at startup.
pub fn ensure_ca_file(ca: Option<CaFile>) -> Result<(), TrustError> {
    ca.map_or(Ok(()), |ca| private_roots(ca).map(|_| ()))
}

/// Who may sign the peer's certificate: the CA file's certificates alone when one is set,
/// else the system trust store.
pub fn roots(ca: Option<CaFile>) -> Result<RootCertStore, TrustError> {
    match ca {
        Some(ca) => private_roots(ca),
        None => system_roots(),
    }
}

/// A client configuration over `roots(ca)`. The provider is named, so the build does not depend
/// on which rustls features other crates enable.
pub fn client_config(ca: Option<CaFile>) -> Result<ClientConfig, TrustError> {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    Ok(ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()?
        .with_root_certificates(roots(ca)?)
        .with_no_client_auth())
}

/// Every certificate of the file, and nothing else. One bad certificate refuses the file: a
/// partly loaded CA list would fail later and less clearly.
fn private_roots(ca: CaFile) -> Result<RootCertStore, TrustError> {
    let read = |error: pem::Error| match error {
        pem::Error::Io(_) => TrustError::Unreadable(ca.setting),
        _ => TrustError::NotPem(ca.setting),
    };
    let mut roots = RootCertStore::empty();
    for certificate in CertificateDer::pem_file_iter(ca.path).map_err(read)? {
        roots
            .add(certificate.map_err(read)?)
            .map_err(|error| TrustError::BadCertificate(ca.setting, error))?;
    }
    if roots.is_empty() {
        return Err(TrustError::NoCertificate(ca.setting));
    }
    Ok(roots)
}

fn system_roots() -> Result<RootCertStore, TrustError> {
    let mut roots = RootCertStore::empty();
    let (added, _) =
        roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    if added == 0 {
        return Err(TrustError::NoSystemRoots);
    }
    Ok(roots)
}
