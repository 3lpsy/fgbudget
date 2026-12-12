use fgbudget_actual_math::Month;
use fgbudget_actual_queries::Date;
use fgbudget_changes as changes;
use fgbudget_sync_core::Change;
use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use serde_json::Value as Json;

use changes::{
    ChangeError, CloseTransfer, MoveSource, NewAccount, NewPart, NewTransaction, Now, RuleRow,
    SplitPart, TransactionEdit,
};

use super::Labels;

fn text<'a>(step: &'a Json, key: &str) -> Option<&'a str> {
    step.get(key).and_then(Json::as_str)
}

fn need<'a>(step: &'a Json, key: &str) -> &'a str {
    text(step, key).unwrap_or_else(|| panic!("step has no {key}: {step}"))
}

fn amount(step: &Json, key: &str) -> i64 {
    step[key]
        .as_i64()
        .unwrap_or_else(|| panic!("step has no {key}: {step}"))
}

fn month(step: &Json) -> Month {
    need(step, "month").parse().unwrap()
}

fn date(step: &Json) -> Date {
    need(step, "date").parse().unwrap()
}

/// `Some(None)` for an explicit null, as the edit steps clear fields.
fn edit_text(set: &Json, key: &str, map: impl Fn(&str) -> String) -> Option<Option<String>> {
    match set.get(key) {
        None => None,
        Some(Json::Null) => Some(None),
        Some(value) => Some(Some(map(value.as_str().unwrap()))),
    }
}

async fn transfer_payee(db: &DatabaseConnection, account: &str) -> String {
    let sql = "SELECT id FROM payees WHERE transfer_acct = ?";
    let statement = Statement::from_sql_and_values(DbBackend::Sqlite, sql, [account.into()]);
    let row = db.query_one_raw(statement).await.unwrap().unwrap();
    row.try_get_by_index(0).unwrap()
}

/// A step's payee: a transfer to `transfer_to`'s account, or the payee it names.
async fn payee(db: &DatabaseConnection, labels: &Labels, step: &Json) -> Option<String> {
    if let Some(account) = text(step, "transfer_to") {
        return Some(transfer_payee(db, &labels.id(account)).await);
    }
    text(step, "payee").map(|label| labels.id(label))
}

fn opt_id(labels: &Labels, step: &Json, key: &str) -> Option<String> {
    text(step, key).map(|label| labels.id(label))
}

/// Runs one step of a scenario through the builders, as generate.js runs it through upstream.
pub async fn run_step(
    db: &DatabaseConnection,
    now: Now,
    labels: &Labels,
    step: &Json,
) -> Result<Vec<Change>, ChangeError> {
    let id = |key: &str| labels.id(need(step, key));
    let op = need(step, "op");
    match op {
        "account-create" => {
            let account = NewAccount {
                id: need(step, "key").to_owned(),
                name: need(step, "name").to_owned(),
                offbudget: step["offbudget"].as_bool().unwrap_or(false),
                balance: step["balance"].as_i64().unwrap_or(0),
            };
            changes::create_account(db, now, &account).await
        }
        "account-rename" => changes::rename_account(db, &id("account"), need(step, "name")).await,
        "account-close" => {
            let transfer = text(step, "transfer_account").map(|account| CloseTransfer {
                account: labels.id(account),
                category: opt_id(labels, step, "transfer_category"),
                transaction_id: text(step, "key").map_or_else(changes::new_id, str::to_owned),
            });
            changes::close_account(db, now, &id("account"), transfer.as_ref()).await
        }
        "account-reopen" => changes::reopen_account(db, &id("account")).await,
        "account-delete" => changes::delete_account(db, &id("account")).await,

        "group-create" => {
            let hidden = step["hidden"].as_bool().unwrap_or(false);
            changes::create_category_group(db, need(step, "key"), need(step, "name"), false, hidden)
                .await
        }
        "group-rename" => {
            changes::rename_category_group(db, &id("group"), need(step, "name")).await
        }
        "group-hide" => {
            let hidden = step["hidden"].as_bool().unwrap();
            changes::set_category_group_hidden(db, &id("group"), hidden).await
        }
        "group-move" => {
            let before = opt_id(labels, step, "before");
            changes::move_category_group(db, &id("group"), before.as_deref()).await
        }
        "group-delete" => {
            let transfer = opt_id(labels, step, "transfer");
            changes::delete_category_group(db, now, &id("group"), transfer.as_deref()).await
        }

        "category-create" => {
            let hidden = step["hidden"].as_bool().unwrap_or(false);
            let (key, name) = (need(step, "key"), need(step, "name"));
            changes::create_category(db, key, name, &id("group"), hidden).await
        }
        "category-rename" => {
            changes::rename_category(db, &id("category"), need(step, "name")).await
        }
        "category-hide" => {
            let hidden = step["hidden"].as_bool().unwrap();
            changes::set_category_hidden(db, &id("category"), hidden).await
        }
        "category-move" => {
            let before = opt_id(labels, step, "before");
            changes::move_category(db, &id("category"), &id("group"), before.as_deref()).await
        }
        "category-delete" => {
            let transfer = opt_id(labels, step, "transfer");
            changes::delete_category(db, now, &id("category"), transfer.as_deref()).await
        }

        "payee-create" => changes::create_payee(need(step, "key"), need(step, "name")),
        "payee-rename" => changes::rename_payee(db, &id("payee"), need(step, "name")).await,
        "payee-merge" => {
            let sources: Vec<String> = step["sources"]
                .as_array()
                .unwrap()
                .iter()
                .map(|source| labels.id(source.as_str().unwrap()))
                .collect();
            changes::merge_payees(db, &id("target"), &sources).await
        }
        "payee-delete" => changes::delete_payee(db, &id("payee")).await,

        "txn-add" => {
            let mut parts = Vec::new();
            for part in step["parts"].as_array().into_iter().flatten() {
                parts.push(NewPart {
                    id: need(part, "key").to_owned(),
                    amount: amount(part, "amount"),
                    payee: payee(db, labels, part).await,
                    category: opt_id(labels, part, "category"),
                    notes: text(part, "notes").map(str::to_owned),
                });
            }
            let transaction = NewTransaction {
                schedule: None,
                id: need(step, "key").to_owned(),
                account: id("account"),
                date: date(step),
                amount: amount(step, "amount"),
                payee: payee(db, labels, step).await,
                category: opt_id(labels, step, "category"),
                notes: text(step, "notes").map(str::to_owned),
                cleared: step["cleared"].as_bool().unwrap_or(true),
                imported_id: text(step, "imported_id").map(str::to_owned),
                imported_payee: text(step, "imported_payee").map(str::to_owned),
                parts,
            };
            changes::add_transactions(db, now, &[transaction]).await
        }
        "txn-edit" => {
            let set = &step["set"];
            let label = |id: &str| labels.id(id);
            let mut edit = TransactionEdit {
                account: text(set, "account").map(label),
                date: text(set, "date").map(|d| d.parse().unwrap()),
                amount: set.get("amount").and_then(Json::as_i64),
                payee: edit_text(set, "payee", label),
                category: edit_text(set, "category", label),
                notes: edit_text(set, "notes", str::to_owned),
                cleared: set.get("cleared").and_then(Json::as_bool),
            };
            if let Some(account) = text(set, "transfer_to") {
                edit.payee = Some(Some(transfer_payee(db, &labels.id(account)).await));
            }
            changes::edit_transaction(db, now, &id("txn"), &edit).await
        }
        "txn-split" => {
            let parts = step["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|part| SplitPart {
                    id: text(part, "existing")
                        .map_or_else(|| need(part, "key").to_owned(), |e| labels.id(e)),
                    amount: amount(part, "amount"),
                    payee: opt_id(labels, part, "payee"),
                    category: opt_id(labels, part, "category"),
                    notes: text(part, "notes").map(str::to_owned),
                });
            let parts: Vec<SplitPart> = parts.collect();
            changes::split_transaction(db, now, &id("txn"), &parts).await
        }
        "txn-delete" => changes::delete_transaction(db, &id("txn")).await,
        "txn-unsplit" => changes::unsplit_transaction(db, &id("txn")).await,

        "budget-set" => {
            changes::set_budget_amount(db, month(step), &id("category"), amount(step, "amount"))
                .await
        }
        "budget-carryover" => {
            let flag = step["flag"].as_bool().unwrap();
            changes::set_carryover(db, now.today, month(step), &id("category"), flag).await
        }
        "budget-hold" => {
            changes::hold_for_next_month(db, now.today, month(step), amount(step, "amount")).await
        }
        "budget-reset-hold" => changes::reset_hold(db, month(step)).await,
        "budget-move" => {
            let to = match need(step, "to") {
                "to-budget" => None,
                label => Some(labels.id(label)),
            };
            let from = id("from");
            changes::move_budget(
                db,
                now,
                month(step),
                &from,
                to.as_deref(),
                amount(step, "amount"),
            )
            .await
        }
        "budget-cover" => {
            let from = match need(step, "from") {
                "to-budget" => MoveSource::ToBudget,
                label => MoveSource::Category(labels.id(label)),
            };
            let cover = step.get("amount").and_then(Json::as_i64);
            changes::cover_overspending(db, now, month(step), &id("to"), &from, cover).await
        }

        "reconcile" => {
            let adjustment = text(step, "key").map_or_else(changes::new_id, str::to_owned);
            let balance = amount(step, "statement_balance");
            changes::reconcile_account(db, now, &id("account"), balance, &adjustment).await
        }
        "rule-create" | "rule-update" => {
            let rule = RuleRow {
                stage: text(step, "stage").map(str::to_owned),
                conditions_op: need(step, "conditions_op").to_owned(),
                conditions: need(&step["stored"], "conditions").to_owned(),
                actions: need(&step["stored"], "actions").to_owned(),
            };
            if op == "rule-create" {
                changes::create_rule(need(step, "key"), &rule)
            } else {
                changes::update_rule(db, &id("rule"), &rule).await
            }
        }
        "rule-delete" => changes::delete_rule(db, &id("rule")).await,
        "budget-name" => changes::set_budget_name(need(step, "name")),
        other => panic!("unknown step {other}"),
    }
}
