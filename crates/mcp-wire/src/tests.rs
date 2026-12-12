use serde_json::{Value as Json, json};

use crate::codes::{
    HEADER_MISMATCH, INVALID_PARAMS, INVALID_REQUEST, PARSE_ERROR, UNSUPPORTED_VERSION,
};
use crate::{
    Answer, Era, Header, Id, Incoming, MODERN, Request, Sent, ServerInfo, initialize, read,
    tool_list,
};

const SERVER: ServerInfo = ServerInfo {
    name: "fgbudget",
    version: "0.0.0",
};

fn modern_body(method: &str, params: Json) -> Vec<u8> {
    let mut params = params;
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    json!({"jsonrpc": "2.0", "id": 7, "method": method, "params": params})
        .to_string()
        .into_bytes()
}

fn modern_sent<'a>(method: &'a str, name: Header<'a>) -> Sent<'a> {
    Sent {
        protocol_version: Header::Once(MODERN),
        method: Header::Once(method),
        name,
    }
}

fn refusal(answer: Answer) -> (u16, i64) {
    let body = answer.body.unwrap();
    let code = body["error"]["code"].as_i64().unwrap();
    (answer.status, code)
}

fn request(incoming: Incoming) -> Request {
    match incoming {
        Incoming::Request(request) => request,
        Incoming::Accepted => panic!("a request"),
    }
}

#[test]
fn mcp_wire_reads_a_modern_call_whose_headers_agree() {
    let body = modern_body("tools/call", json!({"name": "list_accounts"}));
    let plain = modern_sent("tools/call", Header::Once("list_accounts"));
    let read_plain = request(read(&body, plain).unwrap());
    assert_eq!(read_plain.era, Era::Modern);
    assert_eq!(
        (read_plain.id, read_plain.method.as_str()),
        (Id::Number(7), "tools/call")
    );
    // `list_accounts` in base64.
    let encoded = modern_sent(
        "tools/call",
        Header::Once("=?base64?bGlzdF9hY2NvdW50cw==?="),
    );
    assert_eq!(request(read(&body, encoded).unwrap()).era, Era::Modern);
}

#[test]
fn mcp_wire_refuses_a_modern_request_whose_headers_disagree() {
    let body = modern_body("tools/call", json!({"name": "list_accounts"}));
    let cases = [
        modern_sent("tools/call", Header::Once("list_payees")),
        modern_sent("tools/call", Header::Absent),
        modern_sent("tools/list", Header::Once("list_accounts")),
        Sent {
            protocol_version: Header::Absent,
            ..modern_sent("tools/call", Header::Once("list_accounts"))
        },
        Sent {
            protocol_version: Header::Once("2025-11-25"),
            ..modern_sent("tools/call", Header::Once("list_accounts"))
        },
    ];
    for sent in cases {
        let refused = read(&body, sent).unwrap_err();
        assert_eq!(refusal(refused), (400, HEADER_MISMATCH), "{sent:?}");
    }
    let no_capabilities = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list",
        "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": MODERN}}});
    let sent = modern_sent("tools/list", Header::Absent);
    let refused = read(no_capabilities.to_string().as_bytes(), sent).unwrap_err();
    assert_eq!(refusal(refused), (400, INVALID_PARAMS));
    let header_only = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    let refused = read(header_only.to_string().as_bytes(), sent).unwrap_err();
    assert_eq!(refusal(refused), (400, INVALID_PARAMS));
}

#[test]
fn mcp_wire_names_the_supported_versions_for_an_unknown_one() {
    let future = json!({"jsonrpc": "2.0", "id": "a", "method": "tools/list",
        "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "2099-01-01"}}});
    let refused = read(future.to_string().as_bytes(), Sent::default()).unwrap_err();
    let body = refused.body.clone().unwrap();
    assert_eq!(refusal(refused), (400, UNSUPPORTED_VERSION));
    assert_eq!(body["id"], "a");
    assert_eq!(body["error"]["data"]["requested"], "2099-01-01");
    assert_eq!(body["error"]["data"]["supported"][0], MODERN);
    let legacy = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    let sent = Sent {
        protocol_version: Header::Once("2024-11-05"),
        ..Sent::default()
    };
    let refused = read(legacy.to_string().as_bytes(), sent).unwrap_err();
    assert_eq!(refusal(refused), (400, UNSUPPORTED_VERSION));
}

#[test]
fn mcp_wire_reads_legacy_requests_by_header_or_default() {
    let ping = json!({"jsonrpc": "2.0", "id": "p", "method": "ping"}).to_string();
    let plain = request(read(ping.as_bytes(), Sent::default()).unwrap());
    assert_eq!(plain.era, Era::Legacy("2025-03-26"));
    let sent = Sent {
        protocol_version: Header::Once("2025-06-18"),
        ..Sent::default()
    };
    assert_eq!(
        request(read(ping.as_bytes(), sent).unwrap()).era,
        Era::Legacy("2025-06-18")
    );
    let initialized = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
    let taken = read(initialized.to_string().as_bytes(), Sent::default()).unwrap();
    assert_eq!(taken, Incoming::Accepted);
    let reply = json!({"jsonrpc": "2.0", "id": 3, "result": {}});
    let taken = read(reply.to_string().as_bytes(), Sent::default()).unwrap();
    assert_eq!(taken, Incoming::Accepted);
}

#[test]
fn mcp_wire_refuses_what_is_not_one_request() {
    let cases: [(&[u8], i64); 7] = [
        (b"{not json", PARSE_ERROR),
        (
            br#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
            INVALID_REQUEST,
        ),
        (br#""ping""#, INVALID_REQUEST),
        (
            br#"{"jsonrpc":"1.0","id":1,"method":"ping"}"#,
            INVALID_REQUEST,
        ),
        (
            br#"{"jsonrpc":"2.0","id":null,"method":"ping"}"#,
            INVALID_REQUEST,
        ),
        (
            br#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#,
            INVALID_REQUEST,
        ),
        (
            br#"{"jsonrpc":"2.0","id":1,"method":"ping","params":[1]}"#,
            INVALID_REQUEST,
        ),
    ];
    for (body, code) in cases {
        let refused = read(body, Sent::default()).unwrap_err();
        assert_eq!(
            refusal(refused),
            (400, code),
            "{}",
            String::from_utf8_lossy(body)
        );
    }
}

#[test]
fn mcp_wire_shapes_results_for_each_era() {
    let modern = Answer::result(&Id::Number(1), Era::Modern, SERVER, serde_json::Map::new());
    let body = modern.body.unwrap();
    assert_eq!(body["result"]["resultType"], "complete");
    assert_eq!(
        body["result"]["_meta"]["io.modelcontextprotocol/serverInfo"]["name"],
        "fgbudget"
    );
    let legacy = Answer::result(
        &Id::Text("x".into()),
        Era::Legacy("2025-11-25"),
        SERVER,
        serde_json::Map::new(),
    );
    let body = legacy.body.unwrap();
    assert_eq!(body, json!({"jsonrpc": "2.0", "id": "x", "result": {}}));
    let asked = initialize(Some("2025-06-18"), SERVER, "Read budgets.");
    assert_eq!(asked["protocolVersion"], "2025-06-18");
    let newest = initialize(Some("2024-11-05"), SERVER, "Read budgets.");
    assert_eq!(newest["protocolVersion"], "2025-11-25");
    let list = tool_list(Era::Modern, Vec::new());
    assert_eq!(
        (list["cacheScope"].as_str(), list["ttlMs"].as_u64()),
        (Some("private"), Some(300_000))
    );
    assert!(
        tool_list(Era::Legacy("2025-11-25"), Vec::new())
            .get("ttlMs")
            .is_none()
    );
    let error = Answer::error(401, None, -32001, "No key", None);
    assert!(error.body.unwrap().get("id").is_none());
}
