use fgbudget_webui_model::ExpenseGroup;

pub(crate) struct Group<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub hidden: bool,
    pub amount: i64,
    pub start: i64,
    pub end: i64,
}

pub(crate) struct Distribution<'a> {
    pub groups: Vec<Group<'a>>,
    pub positive: i64,
    pub adjustment: i64,
}

// Dividing cumulative amounts at the same precision keeps adjacent arcs contiguous.
pub(crate) fn share(value: i64, total: i64, scale: i64) -> i64 {
    if total <= 0 {
        return 0;
    }
    ((i128::from(value.max(0)) * i128::from(scale) + i128::from(total) / 2) / i128::from(total))
        as i64
}

impl<'a> Distribution<'a> {
    pub fn new(source: &'a [ExpenseGroup]) -> Self {
        let mut positive = 0;
        let mut adjustment = 0;
        let mut groups: Vec<_> = source
            .iter()
            .map(|g| {
                let mut amount = 0;
                for cat in &g.categories {
                    amount += cat.budgeted.max(0);
                    adjustment += cat.budgeted.min(0);
                }
                positive += amount;
                Group {
                    id: &g.id,
                    name: &g.name,
                    hidden: g.hidden,
                    amount,
                    start: 0,
                    end: 0,
                }
            })
            .collect();
        groups.sort_by_key(|g| std::cmp::Reverse(g.amount));
        let mut covered = 0;
        for group in &mut groups {
            group.start = share(covered, positive, 100000);
            covered += group.amount;
            group.end = share(covered, positive, 100000);
        }
        Self {
            groups,
            positive,
            adjustment,
        }
    }
}
