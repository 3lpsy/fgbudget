//! Deleting a category or a group: where its transactions go, and what else named it.
use crate::state::{InboxRowKind, Outcome, State};
use fgbudget_webui_model::{ActionField, BackendError};

impl State {
    /// `move_to` takes the category's transactions; it must be another category of the same
    /// kind. Without one they are left without a category.
    pub fn delete_category(&mut self, id: &str, move_to: Option<&str>) -> Outcome {
        if !self.categories.iter().any(|category| category.id == id) {
            return Err(BackendError::NotFound);
        }
        if let Some(target) = move_to {
            self.ensure_category(target)?;
            if target == id || self.is_income_category(target) != self.is_income_category(id) {
                return Err(BackendError::invalid(
                    "Choose another category of the same kind",
                ));
            }
        }
        let moved = move_to.map(str::to_owned);
        for transaction in &mut self.transactions {
            if transaction.category_id.as_deref() == Some(id) {
                transaction.category_id = moved.clone();
            }
            for split in &mut transaction.splits {
                if split.category_id.as_deref() == Some(id) {
                    split.category_id = moved.clone();
                }
            }
        }
        // A rule that set the category sets the new one, or goes when there is none.
        for rule in &mut self.rules {
            rule.rule.actions.retain_mut(|action| {
                if action.field != ActionField::Category || action.value != id {
                    return true;
                }
                match &moved {
                    Some(target) => {
                        action.value = target.clone();
                        true
                    }
                    None => false,
                }
            });
        }
        self.rules.retain(|rule| !rule.rule.actions.is_empty());
        for item in &mut self.inbox {
            if let InboxRowKind::Categorize(suggestion) = &mut item.kind
                && suggestion.as_ref().is_some_and(|s| s.category_id == id)
            {
                *suggestion = None;
            }
        }
        self.budgets.retain(|cell| cell.category_id != id);
        self.categories.retain(|category| category.id != id);
        Ok(())
    }

    /// Deletes the group and every category in it, each as `delete_category` does.
    pub fn delete_category_group(&mut self, id: &str, move_to: Option<&str>) -> Outcome {
        let group = self
            .groups
            .iter()
            .find(|group| group.id == id)
            .ok_or(BackendError::NotFound)?;
        if group.is_income {
            return Err(BackendError::invalid("The income group cannot be deleted"));
        }
        let inside: Vec<String> = self
            .categories
            .iter()
            .filter(|category| category.group_id == id)
            .map(|category| category.id.clone())
            .collect();
        if let Some(target) = move_to {
            self.ensure_category(target)?;
            if inside.iter().any(|category| category == target) || self.is_income_category(target) {
                return Err(BackendError::invalid(
                    "Choose a category outside this group",
                ));
            }
        }
        for category in inside {
            self.delete_category(&category, move_to)?;
        }
        if self.goal.as_ref().is_some_and(|(group, _)| group == id) {
            self.goal = None;
        }
        self.groups.retain(|group| group.id != id);
        Ok(())
    }
}
