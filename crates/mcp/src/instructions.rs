/// What a client's model is told once, at discovery or `initialize`.
pub(crate) const INSTRUCTIONS: &str = "fgbudget keeps household budgets. Start with \
list_budgets. Direct write tools require an explicit budget ID and apply immediately. \
For reads or proposals, budget may be omitted when the caller has a default or only budget. \
Amounts are integers in minor units (cents), and spending is negative. Pass a page's next \
cursor back as after. A propose_ tool files a pending proposal for a person to review.";
