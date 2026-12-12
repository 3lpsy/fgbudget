use std::collections::{HashMap, HashSet};

/// What rules look up outside the transaction, loaded by the caller. Lookups are by raw id, as
/// upstream reads the tables, not through the id mappings.
pub struct World {
    /// Payee id to name, every row of `payees` including deleted ones.
    pub payee_names: HashMap<String, String>,
    /// Lower-cased name to id for payees that are not deleted.
    pub payee_ids_by_name: HashMap<String, String>,
    /// Transfer payees that the current import cannot use (closed, deleted or its own account).
    pub unavailable_transfer_payees: HashSet<String>,
    /// Category id to its group id, every row of `categories`.
    pub category_groups: HashMap<String, Option<String>>,
    /// Account id to its `offbudget` flag.
    pub accounts_offbudget: HashMap<String, bool>,
    /// Schedule id to rule id, every row of `schedules` including deleted ones.
    pub schedule_rules: HashMap<String, String>,
    /// Payees the rules created, in order, as `(id, name)`. The caller inserts them.
    pub created_payees: Vec<(String, String)>,
    new_id: Box<dyn FnMut() -> String>,
}

impl World {
    /// `new_id` mints ids for payees and split children; upstream uses UUID v4.
    pub fn new(new_id: impl FnMut() -> String + 'static) -> Self {
        Self {
            payee_names: HashMap::new(),
            payee_ids_by_name: HashMap::new(),
            unavailable_transfer_payees: HashSet::new(),
            category_groups: HashMap::new(),
            accounts_offbudget: HashMap::new(),
            schedule_rules: HashMap::new(),
            created_payees: Vec::new(),
            new_id: Box::new(new_id),
        }
    }

    pub fn add_payee(&mut self, id: &str, name: &str) {
        self.payee_names.insert(id.to_owned(), name.to_owned());
        self.payee_ids_by_name
            .insert(name.to_lowercase(), id.to_owned());
    }

    pub fn new_id(&mut self) -> String {
        (self.new_id)()
    }

    /// Upstream's `getPayeeByName`, then `insertPayee` when nothing has that name.
    pub(crate) fn payee_for_name(&mut self, name: &str) -> String {
        if let Some(id) = self.payee_ids_by_name.get(&name.to_lowercase()) {
            return id.clone();
        }
        let id = self.new_id();
        self.add_payee(&id, name);
        self.created_payees.push((id.clone(), name.to_owned()));
        id
    }

    /// Rule ids that belong to schedules, except `own`.
    pub(crate) fn other_schedule_rules(&self, own: &str) -> HashSet<&str> {
        self.schedule_rules
            .values()
            .map(String::as_str)
            .filter(|id| *id != own)
            .collect()
    }
}
