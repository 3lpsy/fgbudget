//! The household's reference documents: one in every state, an order list a job can tie to
//! this month's transactions, and one finished job. Every shop and order is invented.
use crate::reference_rows::DocumentRow;
use crate::seed::clock;
use crate::state::State;
use fgbudget_webui_model::{
    Date, ReferenceCounts, ReferenceDocument, ReferenceJob, ReferenceJobState, ReferenceLifespan,
    ReferenceScope, ReferenceSource, ReferenceState,
};

const ADDED_AT: &str = "2026-11-10T08:30:00Z";
const LARGE_DOCUMENTS: usize = 70;
const LONG_TITLE: &str = "Every receipt from the extra large garden storage bench order and \
    the cushions that came in a second box";

/// The orders a job ties: two of this month's Parcelbay purchases, by day and amount.
const ORDERS: &str = "Parcelbay order history\n\n\
    2026-11-15 Order 4471 Household restock 96.00\n\
    2026-11-11 Order 4466 Board game 54.00\n\
    2026-10-02 Order 4410 Gift wrap 12.00";

pub(super) fn document(
    id: &str,
    title: &str,
    lifespan: ReferenceLifespan,
    until: Option<Date>,
    text: &str,
) -> DocumentRow {
    DocumentRow {
        document: ReferenceDocument {
            id: id.to_owned(),
            title: title.to_owned(),
            source: ReferenceSource::Paste,
            file_name: None,
            chars: u32::try_from(text.chars().count()).unwrap_or(0),
            lines: u32::try_from(text.lines().count()).unwrap_or(0),
            lifespan,
            until,
            state: ReferenceState::Active,
            context_terms: Vec::new(),
            created_at: ADDED_AT.to_owned(),
            updated_at: ADDED_AT.to_owned(),
            done_at: None,
        },
        text: text.to_owned(),
    }
}

fn terms(row: DocumentRow, terms: &[&str]) -> DocumentRow {
    let mut row = row;
    row.document.context_terms = terms.iter().map(|term| (*term).to_owned()).collect();
    row
}

fn finished(document_id: &str) -> ReferenceJob {
    let today = clock().today;
    ReferenceJob {
        id: "refjob-october".to_owned(),
        document_id: document_id.to_owned(),
        state: ReferenceJobState::Done,
        failure: None,
        scope: ReferenceScope {
            from: Date::from_days(today.days() - 45),
            to: Date::from_days(today.days() - 16),
            account_id: None,
            include_categorized: true,
            use_model: false,
        },
        rules: Vec::new(),
        counts: ReferenceCounts {
            in_scope: 12,
            entries: 3,
            tied: 2,
            unclear: 1,
            by_rule: 2,
            unchanged: 2,
            ..ReferenceCounts::default()
        },
        proposal_ids: Vec::new(),
        results: Vec::new(),
        started_at: "2026-11-02T10:00:00Z".to_owned(),
        finished_at: Some("2026-11-02T10:00:04Z".to_owned()),
    }
}

pub(super) fn seed_reference(state: &mut State) {
    let today = clock().today;
    let mut orders = terms(
        document(
            "ref-orders",
            "Parcelbay orders, November",
            ReferenceLifespan::Job,
            None,
            ORDERS,
        ),
        &["parcelbay"],
    );
    orders.document.source = ReferenceSource::Upload;
    orders.document.file_name = Some("parcelbay-orders.csv".to_owned());
    let pharmacy = "Tidewater Pharmacy fills the household's prescriptions.\n\n\
        Count it under Household unless the receipt says otherwise.";
    let gifts = "Gifts this season go under Hobbies.\n\nJuniper Bistro dinners are dining.";
    let mut october = document(
        "ref-october",
        "Parcelbay orders, October",
        ReferenceLifespan::Job,
        None,
        "2026-10-02 Order 4410 Gift wrap 12.00",
    );
    october.document.done_at = Some("2026-11-02T10:00:04Z".to_owned());
    state.reference.documents = vec![
        orders,
        terms(
            document(
                "ref-pharmacy",
                "Pharmacy notes",
                ReferenceLifespan::Forever,
                None,
                pharmacy,
            ),
            &["tidewater"],
        ),
        terms(
            document(
                "ref-gifts",
                "Holiday gift list",
                ReferenceLifespan::Until,
                Some(Date::from_days(today.days() + 2)),
                gifts,
            ),
            &["juniper", "gift"],
        ),
        document(
            "ref-summer",
            "Summer trip receipts",
            ReferenceLifespan::Until,
            Some(Date::from_days(today.days() - 40)),
            "2026-08-14 Ferry tickets 64.00",
        ),
        october,
    ];
    state.reference.jobs = vec![finished("ref-october")];
}

/// More documents than a page holds, some with titles longer than a row.
pub(super) fn seed_reference_large(state: &mut State) {
    for number in 0..LARGE_DOCUMENTS {
        let title = match number % 9 {
            0 => LONG_TITLE.to_owned(),
            _ => format!("Order list {}", number + 1),
        };
        let lifespan = ReferenceLifespan::ALL[number % 3];
        let until = (lifespan == ReferenceLifespan::Until)
            .then(|| Date::from_days(clock().today.days() + (number as i64 % 20) - 5));
        let text = format!(
            "2026-11-{:02} Order {} Supplies 1{}.00",
            number % 15 + 1,
            5000 + number,
            number % 10
        );
        let id = format!("ref-large-{number}");
        state
            .reference
            .documents
            .push(document(&id, &title, lifespan, until, &text));
    }
}
