//! Categories and their groups.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::state::{CategoryRow, GroupRow, Outcome, State, clean_name};
use fgbudget_webui_model::{
    BackendError, Category, CategoryApi, CategoryGroup, CategoryInput, CategoryMove, CategoryPatch,
    CategoryUsage, Date, GroupInput, GroupMove, GroupPatch, Month, PlanPoint, TopPayee,
    is_free_name,
};

/// Refuses a name that reads as the Uncategorized row, as the server does. A row keeps the
/// name it has.
fn ensure_free_name(name: &str, current: Option<&str>) -> Outcome {
    if is_free_name(name, current) {
        Ok(())
    } else {
        Err(BackendError::invalid(
            "This name is reserved for transactions without a category",
        ))
    }
}

fn category(row: &CategoryRow) -> Category {
    Category {
        id: row.id.clone(),
        group_id: row.group_id.clone(),
        name: row.name.clone(),
        hidden: row.hidden,
    }
}

impl State {
    fn group(&self, row: &GroupRow) -> CategoryGroup {
        CategoryGroup {
            id: row.id.clone(),
            name: row.name.clone(),
            is_income: row.is_income,
            hidden: row.hidden,
            categories: self
                .categories
                .iter()
                .filter(|c| c.group_id == row.id)
                .map(category)
                .collect(),
        }
    }

    pub fn category_groups(&self) -> Vec<CategoryGroup> {
        self.groups.iter().map(|row| self.group(row)).collect()
    }

    pub fn create_category_group(&mut self, input: GroupInput) -> Outcome<CategoryGroup> {
        let name = clean_name(&input.name)?;
        ensure_free_name(&name, None)?;
        if self
            .groups
            .iter()
            .any(|group| group.name.eq_ignore_ascii_case(&name))
        {
            return Err(BackendError::Conflict(
                "A group has that name already".into(),
            ));
        }
        let row = GroupRow {
            id: self.new_id("group"),
            name,
            is_income: false,
            hidden: false,
        };
        let view = self.group(&row);
        self.groups.push(row);
        Ok(view)
    }

    pub fn update_category_group(&mut self, id: &str, patch: GroupPatch) -> Outcome {
        let name = patch.name.as_deref().map(clean_name).transpose()?;
        let row = self
            .groups
            .iter_mut()
            .find(|group| group.id == id)
            .ok_or(BackendError::NotFound)?;
        if let Some(name) = name {
            ensure_free_name(&name, Some(&row.name))?;
            row.name = name;
        }
        if let Some(hidden) = patch.hidden {
            if row.is_income && hidden {
                return Err(BackendError::invalid("The income group cannot be hidden"));
            }
            row.hidden = hidden;
        }
        Ok(())
    }

    pub fn create_category(&mut self, input: CategoryInput) -> Outcome<Category> {
        let name = clean_name(&input.name)?;
        ensure_free_name(&name, None)?;
        if !self.groups.iter().any(|group| group.id == input.group_id) {
            return Err(BackendError::invalid("No such group"));
        }
        if self
            .categories
            .iter()
            .any(|c| c.group_id == input.group_id && c.name.eq_ignore_ascii_case(&name))
        {
            return Err(BackendError::Conflict(
                "That group has a category of that name already".into(),
            ));
        }
        let row = CategoryRow {
            id: self.new_id("cat"),
            group_id: input.group_id,
            name,
            hidden: false,
        };
        let view = category(&row);
        self.categories.push(row);
        Ok(view)
    }

    pub fn update_category(&mut self, id: &str, patch: CategoryPatch) -> Outcome {
        let name = patch.name.as_deref().map(clean_name).transpose()?;
        let row = self
            .categories
            .iter_mut()
            .find(|category| category.id == id)
            .ok_or(BackendError::NotFound)?;
        if let Some(name) = name {
            ensure_free_name(&name, Some(&row.name))?;
            row.name = name;
        }
        if let Some(hidden) = patch.hidden {
            row.hidden = hidden;
        }
        Ok(())
    }
}

#[async_trait(?Send)]
impl CategoryApi for FixtureBackend {
    async fn category_groups(&self) -> Outcome<Vec<CategoryGroup>> {
        self.read(|state| Ok(state.category_groups()))
    }

    async fn create_category_group(&self, input: GroupInput) -> Outcome<CategoryGroup> {
        self.write(|state| state.create_category_group(input))
    }

    async fn update_category_group(&self, id: &str, patch: GroupPatch) -> Outcome {
        self.write(|state| state.update_category_group(id, patch))
    }

    async fn delete_category_group(&self, id: &str, move_to: Option<&str>) -> Outcome {
        self.write(|state| state.delete_category_group(id, move_to))
    }

    async fn create_category(&self, input: CategoryInput) -> Outcome<Category> {
        self.write(|state| state.create_category(input))
    }

    async fn update_category(&self, id: &str, patch: CategoryPatch) -> Outcome {
        self.write(|state| state.update_category(id, patch))
    }

    async fn delete_category(&self, id: &str, move_to: Option<&str>) -> Outcome {
        self.write(|state| state.delete_category(id, move_to))
    }

    async fn move_category(&self, id: &str, to: CategoryMove) -> Outcome {
        self.write(|state| state.move_category(id, &to))
    }

    async fn move_category_group(&self, id: &str, to: GroupMove) -> Outcome {
        self.write(|state| state.move_category_group(id, &to))
    }

    async fn category_usage(&self, month: Month) -> Outcome<CategoryUsage> {
        self.read(|state| Ok(state.category_usage(month)))
    }

    async fn category_history(&self, id: &str, from: Month, to: Month) -> Outcome<Vec<PlanPoint>> {
        self.read(|state| state.category_history(id, from, to))
    }

    async fn category_group_history(
        &self,
        id: &str,
        from: Month,
        to: Month,
    ) -> Outcome<Vec<PlanPoint>> {
        self.read(|state| state.category_group_history(id, from, to))
    }

    async fn category_top_payees(
        &self,
        id: &str,
        from: Option<Date>,
        to: Option<Date>,
    ) -> Outcome<Vec<TopPayee>> {
        self.read(|state| state.category_top_payees(id, from, to))
    }
}
