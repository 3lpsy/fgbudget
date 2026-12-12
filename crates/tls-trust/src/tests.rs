use crate::{CaFile, TrustError, client_config, ensure_ca_file, roots};

/// A self-signed certificate made for these tests; its key was never kept.
const TEST_CA: &str = "-----BEGIN CERTIFICATE-----
MIIBPTCB5KADAgECAgEBMAoGCCqGSM49BAMCMB0xGzAZBgNVBAMMEmdyZW1saW5r
aXQgdGVzdCBDQTAgFw0yNTAxMDEwMDAwMDBaGA8yMTI1MDEwMTAwMDAwMFowHTEb
MBkGA1UEAwwSZ3JlbWxpbmtpdCB0ZXN0IENBMFkwEwYHKoZIzj0CAQYIKoZIzj0D
AQcDQgAEI96dOncteQt3gSCwe+khafoNzF5QvAY6reSo4VPHB+qn9ZPlHIfY/w5E
4ti6OzagKFZpEVD6SxZ+NEpEGcVgoaMTMBEwDwYDVR0TAQH/BAUwAwEB/zAKBggq
hkjOPQQDAgNIADBFAiApRN2dy+7CIgKFdpRtbrwGthy4yvxOvLlCuNRB/HwFiQIh
AIM3fdamA4fsQfXZLXY35cEV8Bk514JRvIl19fVkmpIB
-----END CERTIFICATE-----
";
const SETTING: &str = "example.ca_file";

#[test]
fn a_ca_file_is_the_only_trust() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("ca.pem");
    std::fs::write(&path, TEST_CA).expect("the CA file");
    let ca = Some(CaFile {
        setting: SETTING,
        path: &path,
    });

    // One root: the file's certificate, with nothing of the system store beside it.
    assert_eq!(roots(ca).expect("the roots").len(), 1);
    assert!(ensure_ca_file(ca).is_ok());
    assert!(client_config(ca).is_ok());
    assert!(ensure_ca_file(None).is_ok());
}

#[test]
fn an_unusable_ca_file_is_refused_with_its_reason() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let path = directory.path().join("ca.pem");
    let refusal = |content: &str| {
        std::fs::write(&path, content).expect("the CA file");
        let ca = CaFile {
            setting: SETTING,
            path: &path,
        };
        roots(Some(ca)).expect_err("a refusal")
    };

    assert!(matches!(refusal(""), TrustError::NoCertificate(_)));
    assert!(matches!(
        refusal("not a certificate\n"),
        TrustError::NoCertificate(_)
    ));
    let cut = TEST_CA.replace("-----END CERTIFICATE-----\n", "");
    assert!(matches!(refusal(&cut), TrustError::NotPem(_)));
    let not_x509 = "-----BEGIN CERTIFICATE-----\nAAAA\n-----END CERTIFICATE-----\n";
    assert!(matches!(refusal(not_x509), TrustError::BadCertificate(..)));
    // One bad certificate refuses the whole file.
    let mixed = format!("{TEST_CA}{not_x509}");
    assert!(matches!(refusal(&mixed), TrustError::BadCertificate(..)));

    let missing = directory.path().join("missing.pem");
    let ca = CaFile {
        setting: SETTING,
        path: &missing,
    };
    let error = roots(Some(ca)).expect_err("a refusal");
    assert!(matches!(error, TrustError::Unreadable(_)));
    assert_eq!(error.to_string(), "could not read example.ca_file");
}
