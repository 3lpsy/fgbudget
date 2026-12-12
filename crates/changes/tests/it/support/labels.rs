use std::collections::{BTreeMap, HashMap};

use sea_orm::{ConnectionTrait, DatabaseConnection, DbBackend, Statement};
use serde_json::Value as Json;

/// The vector's names for rows. A row the test created itself has its label as its id; a row a
/// builder created has a random UUID and is named by the generator's rules.
pub struct Labels {
    seeds: HashMap<String, String>,
    by_id: BTreeMap<String, String>,
    by_label: HashMap<String, String>,
}

/// The shape of `uuid::Uuid::to_string`; no label in the vectors has it.
pub fn is_uuid(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut gap = false;
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            gap = false;
        } else if !gap {
            out.push('-');
            gap = true;
        }
    }
    out
}

async fn rows(db: &DatabaseConnection, sql: &str) -> Vec<Vec<Option<String>>> {
    let statement = Statement::from_string(DbBackend::Sqlite, sql.to_owned());
    let found = db.query_all_raw(statement).await.unwrap();
    found
        .iter()
        .map(|row| {
            (0..4)
                .map(|i| row.try_get_by_index::<Option<String>>(i).unwrap_or(None))
                .collect()
        })
        .collect()
}

impl Labels {
    pub fn new(seeds: &Json) -> Self {
        let seeds = seeds
            .as_object()
            .unwrap()
            .iter()
            .map(|(label, id)| (label.clone(), id.as_str().unwrap().to_owned()))
            .collect();
        Self {
            seeds,
            by_id: BTreeMap::new(),
            by_label: HashMap::new(),
        }
    }

    /// The id a step's label names: a seed, a named builder row, or the label itself.
    pub fn id(&self, label: &str) -> String {
        if let Some(id) = self.seeds.get(label).or_else(|| self.by_label.get(label)) {
            return id.clone();
        }
        label.to_owned()
    }

    fn label(&self, id: &str) -> Option<String> {
        if is_uuid(id) {
            self.by_id.get(id).cloned()
        } else {
            Some(id.to_owned())
        }
    }

    fn set(&mut self, id: &str, label: String) {
        assert!(
            !self.by_label.contains_key(&label),
            "duplicate label {label}"
        );
        self.by_label.insert(label.clone(), id.to_owned());
        self.by_id.insert(id.to_owned(), label);
    }

    /// Names every builder row still unnamed, by the generator's rules.
    pub async fn name_new(&mut self, db: &DatabaseConnection) {
        let payees = "SELECT id, transfer_acct, name, NULL FROM payees ORDER BY rowid";
        for row in rows(db, payees).await {
            let id = row[0].clone().unwrap();
            if !is_uuid(&id) || self.by_id.contains_key(&id) {
                continue;
            }
            let label = match &row[1] {
                Some(account) => format!("{}:payee", self.label(account).unwrap()),
                None => format!("payee:{}", slug(row[2].as_deref().unwrap_or_default())),
            };
            self.set(&id, label);
        }
        let transactions = "SELECT id, acct, transferred_id, CAST(starting_balance_flag AS TEXT) \
                            FROM transactions ORDER BY rowid";
        let found = rows(db, transactions).await;
        loop {
            let mut named = false;
            for row in &found {
                let id = row[0].clone().unwrap();
                if !is_uuid(&id) || self.by_id.contains_key(&id) {
                    continue;
                }
                let label = if row[3].as_deref() == Some("1") {
                    format!("{}:start", self.label(row[1].as_deref().unwrap()).unwrap())
                } else if let Some(other) = row[2].as_deref().and_then(|o| self.label(o)) {
                    format!("{other}~")
                } else {
                    continue;
                };
                self.set(&id, label);
                named = true;
            }
            if !named {
                break;
            }
        }
    }

    /// `text` with every named UUID replaced by its label.
    pub fn apply(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (id, label) in &self.by_id {
            if out.contains(id.as_str()) {
                out = out.replace(id.as_str(), label);
            }
        }
        out
    }
}
