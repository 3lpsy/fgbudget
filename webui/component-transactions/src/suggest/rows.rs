use fgbudget_webui_model::{Confidence, Id, Suggestions, Transaction};

/// One asked transaction as the review sheet lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewRow {
    pub id: Id,
    pub payee: String,
    pub amount: i64,
    /// The suggested category's id and name; none when the model named none or was not asked.
    pub category: Option<(Id, String)>,
    pub is_sure: bool,
    /// The model's reason, or in plain words why the row has no suggestion.
    pub reason: String,
}

/// Why a transaction got no answer, in words.
fn error_words(code: &str) -> &'static str {
    match code {
        "not_found" => "It is no longer there",
        "not_applicable" => "A transfer, a split or a row without a payee has none to suggest",
        "model-unavailable" => "The model did not answer",
        "model-unusable" => "The model's reply could not be used",
        _ => "No suggestion",
    }
}

/// The answers in the order they came, each with the payee and amount of its transaction
/// out of `transactions`, the rows on screen.
pub fn review_rows(transactions: &[Transaction], found: &Suggestions) -> Vec<ReviewRow> {
    let rows = found.items.iter().map(|item| {
        let shown = transactions.iter().find(|row| row.id == item.id);
        let payee = shown.map(|row| row.payee_name.as_str()).unwrap_or_default();
        let payee = if payee.is_empty() { "No payee" } else { payee };
        let category = item.suggestion.as_ref().and_then(|suggested| {
            Some((
                suggested.category_id.clone()?,
                suggested.category_name.clone()?,
            ))
        });
        let reason = match (&item.suggestion, &item.error) {
            (Some(suggested), _) => suggested.reason.trim().to_owned(),
            (None, Some(code)) => error_words(code).to_owned(),
            (None, None) => error_words("").to_owned(),
        };
        ReviewRow {
            id: item.id.clone(),
            payee: payee.to_owned(),
            amount: shown.map(|row| row.amount).unwrap_or_default(),
            is_sure: category.is_some()
                && item
                    .suggestion
                    .as_ref()
                    .is_some_and(|suggested| suggested.confidence == Confidence::High),
            category,
            reason,
        }
    });
    rows.collect()
}

/// The rows ticked when the sheet opens: every one a category came back for.
pub fn preticked(rows: &[ReviewRow]) -> Vec<Id> {
    let with_category = rows.iter().filter(|row| row.category.is_some());
    with_category.map(|row| row.id.clone()).collect()
}

/// The ticked rows under the category each is to get, in the order the categories first
/// appear: one bulk write per entry, since a bulk write sets one category.
pub fn by_category(rows: &[ReviewRow], ticked: &[Id]) -> Vec<(Id, Vec<Id>)> {
    let mut groups: Vec<(Id, Vec<Id>)> = Vec::new();
    for row in rows.iter().filter(|row| ticked.contains(&row.id)) {
        let Some((category, _)) = &row.category else {
            continue;
        };
        match groups.iter_mut().find(|(id, _)| *id == *category) {
            Some((_, ids)) => ids.push(row.id.clone()),
            None => groups.push((category.clone(), vec![row.id.clone()])),
        }
    }
    groups
}
