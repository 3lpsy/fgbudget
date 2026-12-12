use std::collections::HashMap;

use crate::{ConditionsOp, Rule, ScheduledDate, Transaction};

#[derive(Debug, Clone)]
struct Link {
    target: String,
    date: Option<(usize, ScheduledDate)>,
}

/// Imported charges may qualify for a date exception only if there is a single eligible target.
#[derive(Default, Debug, Clone)]
pub struct ScheduleLinks {
    rules: HashMap<String, Link>,
    today: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Relaxed,
    Native,
}

impl ScheduleLinks {
    pub fn for_import(today: &str) -> Self {
        Self {
            today: today.to_owned(),
            ..Self::default()
        }
    }

    pub fn register(&mut self, rule: &str, target: &str, date: Option<(usize, ScheduledDate)>) {
        self.rules.insert(
            rule.to_owned(),
            Link {
                target: target.to_owned(),
                date,
            },
        );
    }

    fn eligible(
        &self,
        rule: &Rule,
        link: &Link,
        tx: &Transaction,
        off: Option<bool>,
        booked: bool,
    ) -> Option<Match> {
        let Some((index, ScheduledDate::Any)) = link.date else {
            return rule.is_match(tx, off).then_some(Match::Native);
        };
        let date = rule.conditions().get(index)?;
        if date.is_match(tx, off) {
            return rule.is_match(tx, off).then_some(Match::Native);
        }
        if !booked {
            return None;
        }
        let mut others = rule
            .conditions()
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index)
            .map(|(_, c)| c.is_match(tx, off))
            .peekable();
        others.peek()?;
        let holds = match rule.conditions_op {
            ConditionsOp::And => others.all(|c| c),
            ConditionsOp::Or => others.any(|c| c),
        };
        holds.then_some(Match::Relaxed)
    }

    pub(super) fn is_match(
        &self,
        rule: &Rule,
        candidates: &[&Rule],
        tx: &Transaction,
        off: Option<bool>,
        original: &Transaction,
    ) -> bool {
        let Some(link) = self.rules.get(&rule.id) else {
            return rule.is_match(tx, off);
        };
        if original
            .schedule
            .value()
            .is_some_and(|id| id != &link.target)
        {
            return false;
        }
        let booked = original.cleared.value() == Some(&true)
            && original
                .date
                .value()
                .is_some_and(|date| date <= &self.today);
        let Some(priority) = self.eligible(rule, link, tx, off, booked) else {
            return false;
        };
        candidates.iter().all(|other| {
            let Some(target) = self.rules.get(&other.id) else {
                return true;
            };
            if target.target == link.target {
                return true;
            }
            self.eligible(other, target, tx, off, booked)
                .is_none_or(|p| p < priority)
        })
    }
}
