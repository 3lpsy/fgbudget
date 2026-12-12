use fgbudget_route_table::Route;

use crate::{
    accounts, api_keys, bank_connections, categories, inbox, logs, mail, mail_rules, mcp_grants,
    months, notices, payees, proposals, recurring, reference, reports, rules, session, settings,
    transactions,
};

/// The core budget API routes. The router serves them under `/api/v1`, in this order.
pub fn routes() -> Vec<Route> {
    let groups = [
        api_keys::routes(),
        mcp_grants::routes(),
        session::routes(),
        months::routes(),
        categories::routes(),
        accounts::routes(),
        bank_connections::routes(),
        transactions::routes(),
        crate::ignored_transactions::routes(),
        payees::routes(),
        rules::routes(),
        inbox::routes(),
        proposals::routes(),
        recurring::routes(),
        mail::routes(),
        mail_rules::routes(),
        reference::routes(),
        reports::routes(),
        settings::routes(),
        notices::routes(),
        logs::routes(),
    ];
    groups.into_iter().flatten().collect()
}
