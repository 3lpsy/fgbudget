use fgbudget_contract::Household;
use fgbudget_webui_model::{BudgetApi, BudgetInput, ProposalApi, ProposalOrigin, ProposalState};
use rmcp::{
    RoleClient, ServiceExt,
    model::CallToolRequestParams,
    service::RunningService,
    transport::{
        StreamableHttpClientTransport, streamable_http_client::StreamableHttpClientTransportConfig,
    },
};
use serde_json::{Value, json};

async fn connect(household: &Household, read_only: bool) -> RunningService<RoleClient, ()> {
    let key = household.bearer("ada", read_only).await;
    let config =
        StreamableHttpClientTransportConfig::with_uri(format!("{}/mcp", household.origin()))
            .auth_header(key);
    ().serve(StreamableHttpClientTransport::from_config(config))
        .await
        .unwrap()
}

fn request(name: &'static str, args: Value) -> CallToolRequestParams {
    CallToolRequestParams::new(name).with_arguments(args.as_object().unwrap().clone())
}

#[tokio::test]
async fn sdk_clients_can_read_and_only_the_writer_can_file_a_proposal() {
    let household = Household::start_with(|_| {
        "[mcp]\nenabled = true\nallow_proposals = true\n[proposals]\nenabled = true\n".into()
    })
    .await;
    let ui = household.key("ada", false).await;
    let budget = ui
        .create_budget(BudgetInput {
            name: "Home".into(),
        })
        .await
        .unwrap();
    ui.open_budget(&budget.id);

    let reader = connect(&household, true).await;
    let writer = connect(&household, false).await;
    let propose = "propose_create_category";
    let offered = reader.list_all_tools().await.unwrap();
    assert!(offered.iter().any(|tool| tool.name == "list_categories"));
    assert!(
        offered
            .iter()
            .all(|tool| !tool.name.starts_with("propose_"))
    );
    assert!(
        writer
            .list_all_tools()
            .await
            .unwrap()
            .iter()
            .any(|tool| tool.name == propose)
    );

    let result = reader
        .call_tool(request("list_categories", json!({"budget": budget.id})))
        .await
        .unwrap();
    let groups = result.structured_content.unwrap();
    let spending = groups["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["is_income"] == false)
        .unwrap();
    let arguments = json!({"budget": budget.id, "group_id": spending["id"], "name": "Garden"});
    let refused = reader
        .call_tool(request(propose, arguments.clone()))
        .await
        .unwrap();
    assert_eq!(refused.is_error, Some(true));
    assert_eq!(
        refused.structured_content.unwrap()["error"]["code"],
        "unauthorized"
    );

    let filed = writer.call_tool(request(propose, arguments)).await.unwrap();
    assert_eq!(filed.is_error, Some(false));
    let content = filed.structured_content.unwrap();
    let shown = ui.proposal(content["id"].as_str().unwrap()).await.unwrap();
    assert_eq!(
        (shown.origin, shown.state),
        (ProposalOrigin::Mcp, ProposalState::Pending)
    );
    reader.cancel().await.unwrap();
    writer.cancel().await.unwrap();
}
