//! Every scenario of `tests/vectors/changes.json`: the steps upstream's client ran on a new
//! budget, run here through the builders and sync-core, must leave the same rows.

use crate::support::{Labels, TABLES, dump, loose, run_step};
use fgbudget_actual_file::{Metadata, create};
use fgbudget_changes::Now;
use fgbudget_sync_core::Budget;
use serde_json::Value as Json;

const VECTORS: &str = include_str!("../../../../tests/vectors/changes.json");
const NODE: &str = "a1b2c3d4e5f60718";

#[tokio::test]
async fn every_scenario_leaves_the_rows_upstream_left() {
    let doc: Json = serde_json::from_str(VECTORS).unwrap();
    let base = doc["base_millis"].as_u64().unwrap();
    let step_millis = doc["step_millis"].as_u64().unwrap();
    let today = doc["today"].as_str().unwrap().parse().unwrap();
    let mut failures = Vec::new();
    for scenario in doc["scenarios"].as_array().unwrap() {
        let name = scenario["name"].as_str().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let metadata = Metadata::new("invented-changes-1a2b3c", "Invented");
        let db = create(dir.path(), &metadata).await.unwrap();
        let budget = Budget::open(db, NODE.parse().unwrap()).await.unwrap();
        let mut labels = Labels::new(&doc["seeds"]);
        let mut budget_name = None;
        for (index, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            let millis = base + index as u64 * step_millis;
            let now = Now { millis, today };
            let changes = run_step(budget.db(), now, &labels, step)
                .await
                .unwrap_or_else(|error| panic!("{name} step {index}: {error}"));
            if changes.is_empty() {
                continue;
            }
            let emission = budget
                .emit(&changes, millis)
                .await
                .unwrap_or_else(|error| panic!("{name} step {index}: {error}"));
            if let Some(name) = emission.applied().budget_name() {
                budget_name = Some(name.to_owned());
            }
            emission.commit().await.unwrap();
            labels.name_new(budget.db()).await;
        }
        for table in TABLES {
            let got = Json::Array(dump(budget.db(), &labels, table).await);
            let want = &scenario["rows"][table];
            if loose(&got) != loose(want) {
                failures.push(format!("{name} {table}:\n got  {got}\n want {want}"));
            }
        }
        if let Some(want) = scenario.get("budget_name") {
            assert_eq!(budget_name.as_deref(), want.as_str(), "{name}");
        }
    }
    assert!(
        failures.is_empty(),
        "{} tables differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
