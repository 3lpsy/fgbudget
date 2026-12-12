use fgbudget_handlers::AppState;
use fgbudget_handlers::{activity_log, bank, notices, settings};
use fgbudget_handlers_categories as categories;
use fgbudget_handlers_mail as mail;
use fgbudget_handlers_proposals::proposals;
use fgbudget_handlers_recurring as recurring;
use fgbudget_handlers_reference as reference;
use fgbudget_handlers_transactions::{inbox, merges, transactions};

use super::details::Detail;
use super::run::{data, listed, paged, query};
use fgbudget_extractors::BudgetScope;
use fgbudget_wire_meta::ApiError;
use serde_json::Value as Json;

pub(super) async fn run(
    state: &AppState,
    scope: &BudgetScope,
    actor: &fgbudget_auth::Actor,
    read: Detail,
    mut args: Json,
) -> Result<Json, ApiError> {
    // The budget and entity are supplied by the transport, outside a route's typed body.
    let fields = args
        .as_object_mut()
        .ok_or_else(|| ApiError::invalid("Expected arguments"))?;
    fields.remove("budget");
    let row = fields.remove("id");
    let id = || {
        row.as_ref()
            .and_then(Json::as_str)
            .ok_or_else(|| ApiError::invalid("Expected a record ID"))
    };
    let month = || {
        args["month"]
            .as_str()
            .and_then(|month| month.parse().ok())
            .ok_or_else(|| ApiError::invalid("Expected a budget month"))
    };
    macro_rules! page {
        () => {
            query(paged(args.clone(), &state.pages))?
        };
    }
    match read {
        Detail::Features => {
            let about = settings::about::handle(state)
                .data
                .ok_or_else(|| ApiError::panic("Missing server features"))?;
            Ok(
                serde_json::json!({"version":about.version,"features":about.features,"views":about.views}),
            )
        }
        Detail::WorkerJobs => {
            let jobs = state
                .bridge
                .as_ref()
                .map(|worker| settings::status::budget_jobs_for(worker.as_ref(), &scope.file().id));
            Ok(serde_json::json!({"worker":jobs}))
        }
        Detail::ReceiptInbox => {
            data(settings::receipt_inbox::handle(&state.db, &scope.file().id).await?)
        }
        Detail::ExtractPdf => super::content::pdf(state, scope, actor, &args).await,
        Detail::Attachment => super::content::attachment(state, scope, id()?, &args).await,
        Detail::Notices => data(notices::budget::page(state, scope, page!()).await?),
        Detail::Unread => data(notices::budget::count(state, scope).await?),
        Detail::Suggest => data(
            transactions::suggest::one::ask(state.bridge.as_ref(), scope.file(), id()?, false)
                .await?,
        ),
        Detail::SuggestDraft => data(
            transactions::suggest::draft::handle(
                state.bridge.as_ref(),
                scope,
                query(args["data"].clone())?,
            )
            .await?,
        ),
        Detail::SuggestMany => data(
            transactions::suggest::many::ask(
                state.bridge.as_ref(),
                scope.file(),
                query(args["data"].clone())?,
                false,
            )
            .await?,
        ),
        Detail::TestMailRule => {
            data(mail::rules::test::handle(state, scope, query(args["data"].clone())?).await?)
        }
        Detail::Members => listed(
            "members",
            settings::members::handle(&state.db, actor, scope.file()).await?,
        ),
        Detail::Locale => data(settings::locale::handle(&mut scope.read().await?).await?),
        Detail::Model => data(settings::categorizer::handle(state)),
        Detail::BankAccounts => data(
            bank::accounts_page::handle(
                state.bridge.as_ref(),
                actor,
                scope.file(),
                id()?,
                &state.pages,
                page!(),
            )
            .await?,
        ),
        Detail::Activity => {
            data(activity_log::page::handle(state, actor, scope.file(), page!()).await?)
        }

        Detail::Transaction => {
            data(transactions::list::get(&state.db, &mut scope.read().await?, id()?).await?)
        }
        Detail::TransactionDetails => data(transactions::details::get(state, scope, id()?).await?),
        Detail::TransferCandidates => data(
            merges::candidates::handle(
                &state.db,
                &mut scope.read().await?,
                &state.merge,
                id()?,
                true,
            )
            .await?,
        ),
        Detail::MergeCandidates => data(
            merges::candidates::handle(
                &state.db,
                &mut scope.read().await?,
                &state.merge,
                id()?,
                false,
            )
            .await?,
        ),
        Detail::Ignored => data(
            transactions::ignore::list(&state.db, &scope.read().await?, &state.pages, page!())
                .await?,
        ),
        Detail::Summary => {
            data(transactions::summary::handle(&mut scope.read().await?, query(args)?).await?)
        }
        Detail::CategoryUsage => data(
            categories::usage::handle(
                &state.db,
                &state.observe.activity,
                &mut scope.read().await?,
                query(args)?,
            )
            .await?,
        ),
        Detail::CategoryHistory => listed(
            "items",
            categories::history::handle(&mut scope.read().await?, id()?, query(args.clone())?)
                .await?,
        ),
        Detail::GroupHistory => listed(
            "items",
            categories::group_history::handle(
                &mut scope.read().await?,
                id()?,
                query(args.clone())?,
            )
            .await?,
        ),
        Detail::TopPayees => listed(
            "items",
            categories::top_payees::handle(&mut scope.read().await?, id()?, query(args.clone())?)
                .await?,
        ),
        Detail::Breakdown => data(recurring::breakdown::handle(state, scope).await?),
        Detail::RecurringSummary => data(recurring::summary::handle(state, scope).await?),
        Detail::Item => data(recurring::get::handle(state, scope, id()?).await?),
        Detail::Charges => data(recurring::charges::handle(state, scope, id()?, page!()).await?),
        Detail::Suggestions => data(recurring::suggestions::handle(state, scope, page!()).await?),
        Detail::Commitments => data(recurring::commitments::handle(state, scope, month()?).await?),
        Detail::ReferenceSummary => data(reference::summary::handle(state, scope).await?),
        Detail::Documents => data(reference::page::handle(state, scope, page!()).await?),
        Detail::Document => super::content::text_page(
            data(reference::get::handle(state, scope, id()?).await?)?,
            &args,
        ),
        Detail::Job => data(reference::job::handle(state, scope, id()?).await?),
        Detail::Context => data(reference::context::handle(state, scope, query(args)?).await?),
        Detail::MailMessage => {
            super::content::text_page(data(mail::get::handle(state, scope, id()?).await?)?, &args)
        }
        Detail::MailRules => data(mail::rules::page::handle(state, scope, page!()).await?),
        Detail::MailRule => data(mail::rules::get::handle(state, scope, id()?).await?),
        Detail::InboxCounts => {
            data(inbox::counts::handle(state.bridge.as_ref(), scope.file()).await?)
        }
        Detail::ProposalCounts => data(proposals::counts::handle(state, scope.file()).await?),
        Detail::Proposal => data(proposals::get::handle(state, scope.file(), id()?).await?),
    }
}
