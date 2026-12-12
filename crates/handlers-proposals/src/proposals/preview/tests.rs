use fgbudget_wire::ProposalActionData;

use super::rows::{Rows, named_row};

fn filing() -> ProposalActionData {
    ProposalActionData::SetCategory {
        transaction_ids: vec!["tx-0".to_owned()],
        category_id: Some("cat-pets".to_owned()),
    }
}

/// `count` rows that each file one transaction, the last one named `last`.
fn rows(count: usize, last: &str) -> Rows {
    let mut rows = Rows::default();
    for index in 0..count {
        let label = if index + 1 == count {
            last.to_owned()
        } else {
            format!("Invented payee {index}")
        };
        let row = named_row(&format!("tx-{index}"), &label);
        rows.change(row, "Category", (None, Some("Pets".to_owned())));
    }
    rows
}

#[test]
fn a_stored_preview_keeps_200_rows_counts_the_rest_and_rests_on_every_row() {
    let summary = || "File 201 transactions".to_owned();
    let kept = rows(201, "Harbor Vet")
        .finish(&filing(), summary())
        .unwrap();
    assert_eq!(kept.data.rows.len(), 200);
    assert_eq!((kept.data.more, kept.data.affected), (1, 201));
    // A row past the cut still moves the basis, so an approval finds the preview stale.
    let moved = rows(201, "Lantern Cafe")
        .finish(&filing(), summary())
        .unwrap();
    assert_eq!(moved.data.rows, kept.data.rows);
    assert_ne!(moved.basis, kept.basis);

    let exact = rows(200, "Harbor Vet")
        .finish(&filing(), summary())
        .unwrap();
    assert_eq!((exact.data.rows.len(), exact.data.more), (200, 0));
}
