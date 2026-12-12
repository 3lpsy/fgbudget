use fgbudget_webui_model::{
    ActionField, Backend, BackendError, BulkAction, BulkInput, InboxItem, InboxRules, Previous,
    RuleInput,
};
use fgbudget_webui_provider_backend::{Api, ToastAction};

/// What an item's transaction holds before an answer files it: what Undo writes back.
pub fn held(item: &InboxItem) -> Previous {
    Previous {
        id: item.transaction.id.clone(),
        category_id: item.transaction.category_id.clone(),
        payee_id: item.transaction.payee_id.clone(),
        cleared: item.transaction.cleared,
    }
}

/// Takes back what an answer did to the rules, as the server reported it: the moved ones set
/// their old category again and the made ones go. One deleted since is left as it is.
pub(crate) async fn undo_rules(
    backend: &dyn Backend,
    rules: &InboxRules,
) -> Result<(), BackendError> {
    if !rules.moved.is_empty() {
        let listed = backend.rules().await?;
        for moved in &rules.moved {
            let Some(rule) = listed.iter().find(|rule| rule.id == moved.id) else {
                continue;
            };
            let mut input = RuleInput {
                r#match: rule.r#match,
                conditions: rule.conditions.clone(),
                actions: rule.actions.clone(),
            };
            for action in &mut input.actions {
                if action.field == ActionField::Category {
                    moved.category_id.clone_into(&mut action.value);
                }
            }
            backend.update_rule(&moved.id, input).await?;
        }
    }
    for id in &rules.made {
        match backend.delete_rule(id).await {
            Ok(()) | Err(BackendError::NotFound) => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Says what was filed, with the Undo that takes the categories off again in one write and
/// takes back what the answer did to the rules.
pub fn filed_toast(api: Api, said: impl Into<String>, rows: Vec<Previous>, rules: InboxRules) {
    if rows.is_empty() {
        api.toast(said);
        return;
    }
    let undo = ToastAction::new("Undo", move || {
        undo_filing(api, rows.clone(), rules.clone())
    });
    api.offer(said, undo);
}

/// How far an undo got: the rows it put back, if it asked, and what is left with why it
/// stopped.
type Progress = (Option<u32>, Option<(Vec<Previous>, BackendError)>);

/// Puts the rows back, then the rules. Stopped part-way, it says how far it got and offers the
/// rest again, since the toast's Undo was spent with the press; what did change is reloaded.
fn undo_filing(api: Api, rows: Vec<Previous>, rules: InboxRules) {
    let (backend, asked, kept) = (api.backend(), rows.len(), rules.clone());
    api.run(
        async move {
            let mut back = None;
            if !rows.is_empty() {
                let input = BulkInput {
                    ids: Vec::new(),
                    filter: None,
                    action: BulkAction::Restore { rows: rows.clone() },
                };
                match backend.bulk_transactions(input).await {
                    Ok(done) => back = Some(done.applied),
                    Err(error) => return stopped(error, back, rows),
                }
            }
            match undo_rules(&*backend, &rules).await {
                Ok(()) => Ok((back, None)),
                // Rows put back stay so; only the rules are left to try again.
                Err(error) => stopped(error, back, Vec::new()),
            }
        },
        move |(back, left): Progress| {
            let put = back.map(|applied| put_back_words(asked, applied));
            let Some((rows, error)) = left else {
                return api.toast(put.unwrap_or_else(|| "Rules put back".to_owned()));
            };
            let said = match put {
                Some(put) => format!("{put}. The rule is not undone: {error}"),
                None => format!("Not undone: {error}"),
            };
            let rules = kept.clone();
            let again = move || undo_filing(api, rows.clone(), rules.clone());
            api.offer(said, ToastAction::new("Undo", again));
        },
    );
}

/// A stop the person can try again from the toast. A lost session still ends the session.
fn stopped(
    error: BackendError,
    back: Option<u32>,
    rows: Vec<Previous>,
) -> Result<Progress, BackendError> {
    if error == BackendError::Unauthenticated {
        return Err(error);
    }
    Ok((back, Some((rows, error))))
}

/// What the toast says the rows' undo did.
fn put_back_words(asked: usize, applied: u32) -> String {
    if is_whole(asked, applied) {
        format!("Put back {applied}")
    } else {
        format!("Put back {applied}, the others had changed since")
    }
}

/// Whether every row an undo meant to put back was.
fn is_whole(asked: usize, applied: u32) -> bool {
    usize::try_from(applied).is_ok_and(|applied| applied == asked)
}
