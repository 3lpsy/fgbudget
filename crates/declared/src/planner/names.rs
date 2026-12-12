use std::collections::HashMap;

use super::action::Action;

/// The names live rows hold, each in what it must be unique in: a category in its group,
/// a group among all groups. A plan's steps are tried here before any is written.
#[derive(Debug, Clone, Default)]
pub(super) struct Names {
    /// Row id to its domain and its name as clients compare it.
    rows: HashMap<String, (String, String)>,
}

/// Clients compare names trimmed and case aside.
fn folded(name: &str) -> String {
    name.trim().to_uppercase()
}

impl Names {
    pub fn hold(&mut self, id: &str, domain: &str, name: &str) {
        let held = (domain.to_owned(), folded(name));
        self.rows.insert(id.to_owned(), held);
    }

    /// Gives the row a name, a domain or both, unless another row there holds the name.
    fn is_taken(&mut self, id: &str, domain: Option<&str>, name: Option<&str>) -> bool {
        let (held_domain, held_name) = self.rows.get(id).cloned().unwrap_or_default();
        let domain = domain.map_or(held_domain, str::to_owned);
        let name = name.map_or(held_name, folded);
        let is_taken = self
            .rows
            .iter()
            .any(|(other, (d, n))| other != id && *d == domain && *n == name);
        if !is_taken {
            self.rows.insert(id.to_owned(), (domain, name));
        }
        is_taken
    }

    /// The key of the first step that would take a name another row holds, as a client
    /// would refuse it. None: every step goes through.
    pub fn first_clash(mut self, steps: &[Action]) -> Option<String> {
        for step in steps {
            let (key, is_taken) = match step {
                Action::RemoveDefaultGroups { groups } => {
                    for group in groups {
                        self.rows.remove(&group.id);
                    }
                    continue;
                }
                Action::RenameGroup { key, id, name }
                | Action::RenameCategory { key, id, name } => {
                    (key, self.is_taken(id, None, Some(name.as_str())))
                }
                Action::CreateGroup { key, id, name, .. } => {
                    (key, self.is_taken(id, Some(""), Some(name.as_str())))
                }
                Action::CreateCategory {
                    key,
                    id,
                    group,
                    name,
                    ..
                } => (
                    key,
                    self.is_taken(id, Some(group.as_str()), Some(name.as_str())),
                ),
                Action::MoveCategory { key, id, group } => {
                    (key, self.is_taken(id, Some(group.as_str()), None))
                }
                _ => continue,
            };
            if is_taken {
                return Some(key.clone());
            }
        }
        None
    }
}
