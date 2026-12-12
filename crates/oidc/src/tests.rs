use serde_json::{Map, Value, json};

use crate::discovery::{Provider, discovery_url};
use crate::{OidcError, UserInfo, challenge};

fn claims(value: Value) -> Map<String, Value> {
    value.as_object().cloned().unwrap()
}

#[test]
fn the_identity_is_the_first_claim_present_in_upstreams_order() {
    let all = json!({
        "sub": "f3b1", "id": 42, "email": "ada@example.test", "login": "ada-login",
        "preferred_username": "ada", "name": "Ada Example"
    });
    let info = UserInfo::from_claims(&claims(all)).unwrap();
    assert_eq!(info.identity, "ada");
    assert_eq!(info.name.as_deref(), Some("Ada Example"));
    assert_eq!(info.email.as_deref(), Some("ada@example.test"));

    let identity = |value: Value| UserInfo::from_claims(&claims(value)).map(|info| info.identity);
    let login = json!({"sub": "f3b1", "id": 42, "email": "a@example.test", "login": "ada-login"});
    assert_eq!(identity(login).unwrap(), "ada-login");
    let email = json!({"sub": "f3b1", "id": 42, "email": "a@example.test"});
    assert_eq!(identity(email).unwrap(), "a@example.test");
    // A null claim is skipped; a numeric id reads as its digits.
    let id = json!({"sub": "f3b1", "id": 42, "preferred_username": null});
    assert_eq!(identity(id).unwrap(), "42");
    assert_eq!(identity(json!({"sub": "f3b1"})).unwrap(), "f3b1");
    for nobody in [json!({}), json!({"name": "Ada"}), json!({"sub": "  "})] {
        assert!(matches!(identity(nobody), Err(OidcError::NoIdentity)));
    }
}

#[test]
fn the_challenge_is_rfc_7636s_s256() {
    // The worked example of RFC 7636, appendix B.
    assert_eq!(
        challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
        "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
    );
}

#[test]
fn discovery_takes_an_issuer_or_the_documents_own_url_and_refuses_plain_http() {
    let well_known = "https://id.example.test/realms/home/.well-known/openid-configuration";
    assert_eq!(
        discovery_url("https://id.example.test/realms/home"),
        well_known
    );
    assert_eq!(
        discovery_url("https://id.example.test/realms/home/"),
        well_known
    );
    assert_eq!(discovery_url(well_known), well_known);

    let document = |authorize: &str, methods: Value| {
        let document = json!({
            "issuer": "https://id.example.test",
            "authorization_endpoint": authorize,
            "token_endpoint": "https://id.example.test/token",
            "userinfo_endpoint": "https://id.example.test/userinfo",
            "token_endpoint_auth_methods_supported": methods,
        });
        Provider::parse(document.to_string().as_bytes())
    };
    let basic = document("https://id.example.test/authorize", Value::Null).unwrap();
    assert!(!basic.is_post_auth);
    let both = json!(["client_secret_post", "client_secret_basic"]);
    assert!(
        !document("https://id.example.test/authorize", both)
            .unwrap()
            .is_post_auth
    );
    let post = document(
        "http://localhost:9000/authorize",
        json!(["client_secret_post"]),
    );
    assert!(post.unwrap().is_post_auth);
    let plain = document("http://id.example.test/authorize", Value::Null);
    assert!(matches!(plain, Err(OidcError::InsecureEndpoint)));
    assert!(matches!(Provider::parse(b"<html>"), Err(OidcError::Decode)));
}
