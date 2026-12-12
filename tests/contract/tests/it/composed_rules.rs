//! The WebUI client's rule payload is the same one the server returns after reloading a budget.

use crate::common::{category_id, today};
use fgbudget_contract::Household;
use fgbudget_webui_model::{
    Action, ActionField, BackendError, BudgetApi, BudgetInput, Condition, ConditionField,
    ConditionOp, Date, Match, RecurringApi, RecurringCadence, RuleApi, RuleInput, RuleRecurring,
};

#[tokio::test]
async fn the_rule_editor_creates_edits_and_links_the_same_schedule_through_http() {
    let household = Household::start_with(|_| "[recurring]\nenabled = true\n".into()).await;
    let client = household.key("ada", false).await;
    let budget = client
        .create_budget(BudgetInput {
            name: "Home".into(),
        })
        .await
        .unwrap();
    client.open_budget(&budget.id);
    let category = category_id(&client, "Food").await;
    let first = Date::from_days(today(&client).days() + 10);
    let mut draft = RuleInput {
        r#match: Match::All,
        conditions: vec![
            Condition {
                field: ConditionField::ImportedPayee,
                op: ConditionOp::Contains,
                value: "Orchard".into(),
                value_to: None,
            },
            Condition {
                field: ConditionField::ScheduledDate,
                op: ConditionOp::Is,
                value: "any".into(),
                value_to: None,
            },
        ],
        actions: vec![
            Action {
                field: ActionField::Category,
                value: category,
                recurring: None,
            },
            Action {
                field: ActionField::LinkRecurring,
                value: String::new(),
                recurring: Some(RuleRecurring::Schedule {
                    name: Some("Fruit box".into()),
                    cadence: RecurringCadence::Monthly,
                    next_due: first.to_string(),
                }),
            },
        ],
    };
    let created = client.create_rule(draft.clone()).await.unwrap();
    let item_id = created.recurring_id.as_deref().unwrap();
    let reader = household.key("ada", true).await;
    reader.open_budget(&budget.id);
    let listed = reader.rules().await.unwrap();
    let owned = listed.iter().find(|r| r.id == created.id).unwrap();
    assert!(owned.editable);
    assert_eq!(
        (&owned.conditions, &owned.actions),
        (&draft.conditions, &draft.actions)
    );
    assert_eq!(
        reader.update_rule(&created.id, draft.clone()).await,
        Err(BackendError::Forbidden)
    );

    let next = Date::from_days(first.days() + 7);
    draft.actions[1].recurring = Some(RuleRecurring::Schedule {
        name: Some("Orchard box".into()),
        cadence: RecurringCadence::Weekly,
        next_due: next.to_string(),
    });
    client
        .update_rule(&created.id, draft.clone())
        .await
        .unwrap();
    let item = client.recurring_item(item_id).await.unwrap().item;
    assert_eq!(item.cadence, RecurringCadence::Weekly);
    assert_eq!(item.next_due, Some(next));
    assert_eq!(item.name, "Orchard box");

    draft.actions[1].recurring = Some(RuleRecurring::Existing { id: item_id.into() });
    let linked = client.create_rule(draft.clone()).await.unwrap();
    assert!(linked.recurring_id.is_none());
    let rows = reader.rules().await.unwrap();
    let standalone = rows.iter().find(|r| r.id == linked.id).unwrap();
    assert_eq!(standalone.actions, draft.actions);
    assert!(matches!(
        client.delete_recurring(item_id).await,
        Err(BackendError::Conflict(_))
    ));
    client.delete_rule(&linked.id).await.unwrap();
    assert_eq!(client.recurring_item(item_id).await.unwrap().item, item);
    assert!(
        reader
            .rules()
            .await
            .unwrap()
            .iter()
            .any(|r| r.id == created.id)
    );
}
