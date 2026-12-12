//! The MCP endpoint as `serve` wires it from a config file, over real HTTP: off by default,
//! and on, a client reads the budget and files a proposal the web UI's client then shows.

use fgbudget_contract::Household;
use fgbudget_webui_model::{
    BudgetApi, BudgetInput, CategoryApi, ProposalApi, ProposalOrigin, ProposalState, SettingsApi,
};
use serde_json::{Value, json};

const MODERN: &str = "2026-07-28";

/// One POST to `/mcp` with the key as a bearer credential: the status and the JSON answer.
async fn post(
    household: &Household,
    key: &str,
    headers: &[(&str, &str)],
    body: Value,
) -> (u16, Value) {
    let url = format!("{}/mcp", household.origin());
    let mut request = reqwest::Client::new()
        .post(url)
        .bearer_auth(key)
        .header("content-type", "application/json")
        .body(body.to_string());
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    let text = response.text().await.unwrap();
    (status, serde_json::from_str(&text).unwrap_or(Value::Null))
}

/// A modern `tools/call` that must answer: its structured content.
async fn call(household: &Household, key: &str, tool: &str, arguments: Value) -> Value {
    let body = json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {
        "name": tool, "arguments": arguments, "_meta": {
            "io.modelcontextprotocol/protocolVersion": MODERN,
            "io.modelcontextprotocol/clientCapabilities": {}}}});
    let headers = [
        ("mcp-protocol-version", MODERN),
        ("mcp-method", "tools/call"),
        ("mcp-name", tool),
    ];
    let (status, answer) = post(household, key, &headers, body).await;
    assert_eq!(status, 200, "{tool}: {answer}");
    assert_eq!(answer["result"]["isError"], false, "{tool}: {answer}");
    answer["result"]["structuredContent"].clone()
}

#[tokio::test]
async fn mcp_is_off_by_default_and_the_about_says_so() {
    let (household, client, _budget) = Household::with_budget().await;
    assert!(!client.about().await.unwrap().features.mcp);
    let key = household.bearer("ada", false).await;
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "ping"});
    let (status, answer) = post(&household, &key, &[], ping).await;
    assert_eq!(status, 409, "{answer}");
    assert_eq!(answer["error"]["data"]["code"], "feature-disabled");
}

#[tokio::test]
async fn mcp_from_the_config_file_reads_and_files_a_proposal_the_web_ui_shows() {
    let tables = "[proposals]\nenabled = true\n[mcp]\nenabled = true\nallow_proposals = true\n";
    let household = Household::start_with(|_| tables.to_owned()).await;
    let client = household.key("ada", false).await;
    let input = BudgetInput {
        name: "Home".to_owned(),
    };
    let budget = client.create_budget(input).await.unwrap();
    client.open_budget(&budget.id);
    assert!(client.about().await.unwrap().features.mcp);

    let key = household.bearer("ada", false).await;
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "invented-client", "version": "1"}}});
    let (status, answer) = post(&household, &key, &[], init).await;
    let version = answer["result"]["protocolVersion"].as_str();
    assert_eq!((status, version), (200, Some("2025-11-25")), "{answer}");

    let listed = call(
        &household,
        &key,
        "list_categories",
        json!({"budget": budget.id}),
    )
    .await;
    let groups = listed["groups"].as_array().unwrap();
    let spending = groups.iter().find(|group| group["is_income"] == false);
    let group = spending.unwrap()["id"].clone();
    let arguments = json!({"budget": budget.id, "group_id": group, "name": "Invented Garden"});
    let filed = call(&household, &key, "propose_create_category", arguments).await;

    let shown = client
        .proposal(filed["id"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!(
        (shown.origin, shown.state),
        (ProposalOrigin::Mcp, ProposalState::Pending)
    );
    let groups = client.category_groups().await.unwrap();
    let mut categories = groups.iter().flat_map(|group| &group.categories);
    assert!(
        categories.all(|category| category.name != "Invented Garden"),
        "nothing applied"
    );
}
