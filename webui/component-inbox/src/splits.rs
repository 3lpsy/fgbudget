use fgbudget_webui_model::{Receipt, SplitInput};
use fgbudget_webui_money::spread;

/// The split a receipt makes of its transaction: one part per line, in `categories` (one per
/// line, `None` for no category). Whatever the charge holds beyond the lines (shipping, tax)
/// is shared across them by their size, so the parts always sum to `charge` exactly.
pub fn receipt_splits(
    charge: i64,
    receipt: &Receipt,
    categories: &[Option<String>],
) -> Vec<SplitInput> {
    let lines: Vec<i64> = receipt.lines.iter().map(|line| line.amount).collect();
    let extra = charge.abs() - lines.iter().sum::<i64>();
    let shares = spread(extra, &lines);
    let sign = if charge < 0 { -1 } else { 1 };
    receipt
        .lines
        .iter()
        .zip(shares)
        .enumerate()
        .map(|(index, (line, share))| SplitInput {
            category_id: categories.get(index).cloned().flatten(),
            amount: sign * (line.amount + share),
            notes: line.description.clone(),
        })
        .collect()
}
