//! A TLS front for a server a journey runs in its own process: browser monitoring starts only
//! in a secure context and the SDK posts over HTTPS, as a deployment's front does.
use std::net::SocketAddr;
use std::sync::Arc;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::crypto::ring;
use tokio_rustls::rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};

// Public test-only material for 127.0.0.1; only a browser opened with
// `IGNORE_CERTIFICATE_ERRORS` accepts it.
const CERTIFICATE: &str = "MIIBiDCCAS6gAwIBAgIUKeDP6Ebx2+tPE/DDWXbAhwC281wwCgYIKoZIzj0EAwIwJzElMCMGA1UEAwwcUHVibGljIGxvb3BiYWNrIHRlc3QgZml4dHVyZTAgFw0yMDAxMDEwMDAwMDBaGA8yMTIwMDEwMTAwMDAwMFowJzElMCMGA1UEAwwcUHVibGljIGxvb3BiYWNrIHRlc3QgZml4dHVyZTBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABLgpkrUOPMzhqAG+HiafO3xnqq1Ge5VGbXUngxDpKssqH5wAkjUQasj+hOnVRf5Cd0VfvX3c2kTtHOQRR5a6JfKjNjA0MAwGA1UdEwEB/wQCMAAwDwYDVR0RBAgwBocEfwAAATATBgNVHSUEDDAKBggrBgEFBQcDATAKBggqhkjOPQQDAgNIADBFAiAtNSb1C6O4PrfX05DGgRsfSw0XHew2hLlD5MWmn28apgIhAOXe1CClVfNYh1zTXmHdmyU4y9KhM2rA6Bho6qQvGD/g";
const PRIVATE_KEY: &str = "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQg9dM2/7XLaA69qLD6o4E74FopYxSFoyz/AGK5uGyBwB6hRANCAAS4KZK1DjzM4agBvh4mnzt8Z6qtRnuVRm11J4MQ6SrLKh+cAJI1EGrI/oTp1UX+QndFX7193NpE7RzkEUeWuiXy";

/// The Chrome flag that lets a journey's browser accept the fixture certificate.
pub const IGNORE_CERTIFICATE_ERRORS: &str = "--ignore-certificate-errors";

/// Relays each loopback connection, TLS taken off, to `upstream`. Stops when dropped.
pub struct TlsFront {
    pub origin: String,
    task: JoinHandle<()>,
}

impl TlsFront {
    pub async fn start(upstream: SocketAddr) -> Self {
        assert!(
            upstream.ip().is_loopback(),
            "the front relays to loopback only"
        );
        let certificate = CertificateDer::from(STANDARD.decode(CERTIFICATE).unwrap());
        let key = PrivatePkcs8KeyDer::from(STANDARD.decode(PRIVATE_KEY).unwrap());
        let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()
            .expect("fixture TLS versions")
            .with_no_client_auth()
            .with_single_cert(vec![certificate], PrivateKeyDer::Pkcs8(key))
            .expect("fixture identity");
        let acceptor = TlsAcceptor::from(Arc::new(config));
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let origin = format!("https://{}", listener.local_addr().unwrap());
        let task = tokio::spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                let acceptor = acceptor.clone();
                tokio::spawn(async move {
                    let Ok(mut tls) = acceptor.accept(socket).await else {
                        return;
                    };
                    let Ok(mut server) = TcpStream::connect(upstream).await else {
                        return;
                    };
                    let _ = tokio::io::copy_bidirectional(&mut tls, &mut server).await;
                });
            }
        });
        Self { origin, task }
    }
}

impl Drop for TlsFront {
    fn drop(&mut self) {
        self.task.abort();
    }
}
