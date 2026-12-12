use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts, Query};
use axum::http::request::Parts;
use chrono::Utc;
use fgbudget_auth::Actor;
use fgbudget_changes::Now;
use fgbudget_file_store::FileId;
use fgbudget_open_budgets::Registry;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::find_file;
use fgbudget_wire_meta::ApiError;
use serde::Deserialize;

use super::resolve::resolve;
use super::{OpenBudget, ReadBudget, ScopeSettings};

/// The one query parameter every data endpoint shares.
#[derive(Deserialize)]
struct Named {
    budget: Option<String>,
}

/// The budget a request addresses: `?budget=<file id>`, else the actor's default. Extracting
/// it authorizes the actor for the file; `open` or `read` then takes the file's lease.
#[derive(Clone)]
pub struct BudgetScope {
    registry: Arc<Registry>,
    db: DbConnection,
    settings: Arc<ScopeSettings>,
    file: file::Model,
}

impl BudgetScope {
    /// A scope no request authorized, for the server's own work on a budget: the proposals
    /// received mail files. Never built from a file a request names.
    pub fn for_server(
        registry: Arc<Registry>,
        db: DbConnection,
        settings: Arc<ScopeSettings>,
        file: file::Model,
    ) -> Self {
        Self {
            registry,
            db,
            settings,
            file,
        }
    }

    /// The budget a caller names outside a request's query, such as a tool's `budget`
    /// argument, authorized as `?budget=` is; `None` is the actor's default.
    pub async fn named(
        registry: Arc<Registry>,
        db: DbConnection,
        settings: Arc<ScopeSettings>,
        actor: &Actor,
        named: Option<&str>,
    ) -> Result<Self, ApiError> {
        let configured = settings.default_budget.as_deref();
        let file = resolve(&db, actor, named, configured).await?;
        Ok(Self {
            registry,
            db,
            settings,
            file,
        })
    }

    /// The file's row as it was when the request was authorized.
    pub fn file(&self) -> &file::Model {
        &self.file
    }

    /// Waits for the file and holds it alone until the result is dropped. The row is read
    /// again under the lease: the file may have been reset or deleted while this one waited.
    pub async fn open(&self) -> Result<OpenBudget<'_>, ApiError> {
        let lease = self.registry.lock(&self.file_id()?).await;
        let (file, now) = self.current().await?;
        Ok(OpenBudget::new(lease, file, now, self.settings.clone()))
    }

    /// Waits for the file's writer and holds the file to read it until the result is
    /// dropped, beside other readers. For a handler that changes nothing; the row is read
    /// again under the lease as `open` reads it.
    pub async fn read(&self) -> Result<ReadBudget<'_>, ApiError> {
        let lease = self.registry.read(&self.file_id()?).await;
        let (file, now) = self.current().await?;
        Ok(ReadBudget::new(lease, file, now, self.settings.clone()))
    }

    fn file_id(&self) -> Result<FileId, ApiError> {
        FileId::parse(&self.file.id).map_err(|_| ApiError::not_found("Budget not found"))
    }

    /// The file's row as it is now, unless deleted, and the request's moment.
    async fn current(&self) -> Result<(file::Model, Now), ApiError> {
        let file = find_file(&self.db, &self.file.id).await?;
        let file = file.filter(|file| !file.deleted);
        let file = file.ok_or_else(|| ApiError::not_found("Budget not found"))?;
        let now = self.settings.now_at(Utc::now()).ok_or_else(|| {
            tracing::error!("the server clock is outside the calendar");
            ApiError::panic("Internal server error")
        })?;
        Ok((file, now))
    }
}

impl<S> FromRequestParts<S> for BudgetScope
where
    S: Send + Sync,
    Arc<Registry>: FromRef<S>,
    DbConnection: FromRef<S>,
    Arc<ScopeSettings>: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // A route registered as public has no actor to authorize: a bug, answered closed.
        let Some(actor) = parts.extensions.get::<Actor>().cloned() else {
            tracing::error!("a handler asked for the budget of a public route");
            return Err(ApiError::panic("Internal server error"));
        };
        let Query(named) = Query::<Named>::try_from_uri(&parts.uri)
            .map_err(|_| ApiError::invalid("budget must be named once, by its file id"))?;
        let db = DbConnection::from_ref(state);
        let settings = Arc::<ScopeSettings>::from_ref(state);
        let configured = settings.default_budget.as_deref();
        let file = resolve(&db, &actor, named.budget.as_deref(), configured).await?;
        Ok(Self {
            registry: Arc::<Registry>::from_ref(state),
            db,
            settings,
            file,
        })
    }
}
