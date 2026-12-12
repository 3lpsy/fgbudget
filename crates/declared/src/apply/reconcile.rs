use std::path::Path;

use fgbudget_actual_file::{DB_FILE, Metadata, OpenMode, open};
use fgbudget_actual_math::Month;
use fgbudget_changes::Now;
use fgbudget_file_store::{FileId, FileStore};
use fgbudget_open_budgets::FreshBudget;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{find_file, find_user_by_name, has_file_access, list_declared_rows};

use super::execute::{Run, create_user};
use super::people::{People, ensure_known};
use super::remember::{remember, tell};
use super::target::{BudgetPlan, Plan, Target};
use crate::planner::{State, plan_budget};
use crate::{Action, Declaration, Declarations, DeclaredBudget, DeclaredError, Held, file_id};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Plan,
    Apply,
}

/// What `apply` would do now, without doing it. Nothing is stored: a budget that does not
/// exist yet is planned against a new file in a temporary directory, removed at once.
pub async fn plan(
    target: Target<'_>,
    declarations: &Declarations,
    now: Now,
) -> Result<Plan, DeclaredError> {
    run(target, declarations, now, Mode::Plan).await
}

/// Brings the server to the declarations and returns the steps taken, each logged at info
/// before it runs. It stops at the first failure; what was done stays, and a second run
/// continues. A run straight after a complete one plans nothing. What a person changed in a
/// declared row since its declared value was applied is kept, and never fails a run.
pub async fn apply(
    target: Target<'_>,
    declarations: &Declarations,
    now: Now,
) -> Result<Plan, DeclaredError> {
    run(target, declarations, now, Mode::Apply).await
}

async fn run(
    target: Target<'_>,
    declarations: &Declarations,
    now: Now,
    mode: Mode,
) -> Result<Plan, DeclaredError> {
    ensure_known(target.db, declarations).await?;
    let mut people = People::start(target.db).await?;
    let mut plan = Plan::default();
    for budget in &declarations.budgets {
        let key = &budget.declaration.key;
        let file_id = file_id(key);
        let planned = one(target, budget, &file_id, now, mode, &mut people).await;
        let (actions, held) = planned.map_err(|error| error.in_budget(key))?;
        plan.budgets.push(BudgetPlan {
            key: key.clone(),
            file_id,
            actions,
            held,
        });
    }
    Ok(plan)
}

fn announce(key: &str, action: &Action) {
    tracing::info!(declared_budget = key, step = %action, "declared budget step");
}

fn refused(reason: &str) -> DeclaredError {
    DeclaredError::Refused(reason.to_owned())
}

/// The live copy as it stands, through a connection that cannot write: a plan may run beside
/// the server that has the copy open, so it never opens, catches up or rebuilds it.
async fn read_live(live: &Path, month: Month) -> Result<State, DeclaredError> {
    let path = live.join(DB_FILE);
    if !tokio::fs::try_exists(&path).await? {
        return Err(refused(
            "the budget has no live copy yet: a server start or an apply builds it",
        ));
    }
    let db = open(&path, OpenMode::ReadOnly).await?;
    let state = State::read(&db, month).await;
    db.close().await?;
    state
}

async fn one(
    target: Target<'_>,
    budget: &DeclaredBudget,
    file_id: &str,
    now: Now,
    mode: Mode,
    people: &mut People,
) -> Result<(Vec<Action>, Vec<Held>), DeclaredError> {
    let declaration = &budget.declaration;
    let key = declaration.key.as_str();
    let month = now.today.budget_month();
    let month = month.map_err(|_| refused("today is outside the calendar"))?;

    let mut actions = people.plan(target.db, declaration).await?;
    if mode == Mode::Apply {
        for action in &actions {
            announce(key, action);
            create_user(target.db, action).await?;
        }
    }

    let id = FileId::parse(file_id)?;
    let mut lease = target.budgets.lock(&id).await;
    let found = find_file(target.db, file_id).await?;
    if found.as_ref().is_some_and(|file| file.deleted) {
        return Err(refused(
            "the budget was deleted on the server and its file id is not reused: declare it \
             under a new key",
        ));
    }
    let name = declaration.name.as_str();
    let file = match (found, mode) {
        (Some(file), _) => Some(file),
        (None, _) => {
            let create = Action::CreateBudget {
                name: name.to_owned(),
            };
            let made = match mode {
                Mode::Plan => None,
                Mode::Apply => {
                    announce(key, &create);
                    let owner = find_user_by_name(target.db, declaration.owner.as_str()).await?;
                    let owner = owner.ok_or_else(|| refused("the owner does not exist"))?;
                    let fresh = FreshBudget::build(target.data_dir, file_id, name).await?;
                    let stored = lease.store_new(&fresh, name, &owner.id, now.millis);
                    Some(stored.await?)
                }
            };
            actions.push(create);
            made
        }
    };

    let mut steps = Vec::new();
    let (state, recorded) = match &file {
        Some(file) => {
            steps.extend(sharing(target.db, declaration, file).await?);
            let live = FileStore::new(target.data_dir).live_dir(&id);
            let state = match mode {
                Mode::Plan => read_live(&live, month).await?,
                Mode::Apply => {
                    State::read(lease.budget(file, now.millis).await?.db(), month).await?
                }
            };
            let shown = Metadata::read(&live).await?.budget_name;
            if file.name != name || shown.as_deref() != Some(name) {
                steps.push(Action::RenameBudget {
                    name: name.to_owned(),
                });
            }
            (state, list_declared_rows(target.db, file_id).await?)
        }
        None => {
            let members = declaration.members.iter().cloned();
            steps.extend(members.map(|user_name| Action::GrantAccess { user_name }));
            let fresh = FreshBudget::build(target.data_dir, file_id, name).await?;
            let db = fresh.open().await?;
            let state = State::read(&db, month).await;
            db.close().await?;
            (state?, Vec::new())
        }
    };
    let mut outcome = plan_budget(budget, file_id, &state, &recorded, month);
    steps.append(&mut outcome.actions);

    if let (Mode::Apply, Some(file)) = (mode, file) {
        let mut run = Run {
            db: target.db,
            lease: &mut lease,
            file,
            now,
        };
        for step in &steps {
            announce(key, step);
            run.execute(step).await?;
        }
        for row in &outcome.held {
            tracing::info!(declared_budget = key, row = %row, "declared row not applied");
        }
        remember(target.db, &recorded, &outcome).await?;
        tell(target.db, key, file_id, &outcome.held).await?;
    }
    actions.extend(steps);
    Ok((actions, outcome.held))
}

/// Who the declaration gives the budget to and does not have it yet. Access is only ever
/// added: a person given the budget by hand keeps it.
async fn sharing(
    db: &DbConnection,
    declaration: &Declaration,
    file: &file::Model,
) -> Result<Vec<Action>, DeclaredError> {
    let mut actions = Vec::new();
    let owner = find_user_by_name(db, declaration.owner.as_str()).await?;
    if owner.as_ref().map(|user| user.id.as_str()) != Some(file.owner_id.as_str()) {
        actions.push(Action::SetOwner {
            user_name: declaration.owner.clone(),
        });
    }
    for member in &declaration.members {
        let has_access = match find_user_by_name(db, member.as_str()).await? {
            // The owner being replaced keeps access when the owner is set.
            Some(user) if user.id == file.owner_id => true,
            Some(user) => has_file_access(db, &file.id, &user.id).await?,
            None => false,
        };
        if !has_access {
            actions.push(Action::GrantAccess {
                user_name: member.clone(),
            });
        }
    }
    Ok(actions)
}
