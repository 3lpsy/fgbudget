use std::collections::BTreeMap;
use std::fmt;

use fgbudget_orm::user::Role;
use serde::{Deserialize, Deserializer, de::Error};

use super::model::{Declaration, DeclaredAccount, DeclaredGroup, DeclaredUser};
use super::person::PersonName;
use crate::Problem;

/// A declaration file as written. Its people may be left to the people file.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DeclarationFile {
    pub key: String,
    name: String,
    owner: Option<String>,
    members: Option<Vec<String>>,
    #[serde(default)]
    enforce_amounts: bool,
    users: Option<Vec<UserFile>>,
    #[serde(default)]
    accounts: Vec<DeclaredAccount>,
    #[serde(default)]
    category_groups: Vec<DeclaredGroup>,
}

/// One budget's table of the people file.
#[derive(Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct People {
    owner: Option<String>,
    members: Option<Vec<String>>,
    users: Option<Vec<UserFile>>,
}

// Names are private: a table never prints.
impl fmt::Debug for People {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("People(..)")
    }
}

/// Budget key to its people.
pub(super) type PeopleFile = BTreeMap<String, People>;

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct UserFile {
    user_name: String,
    display_name: Option<String>,
    /// `ADMIN` or `BASIC`, upstream's names.
    #[serde(deserialize_with = "role")]
    role: Role,
}

fn role<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Role, D::Error> {
    let text = String::deserialize(deserializer)?;
    Role::parse(&text).ok_or_else(|| D::Error::custom("role must be ADMIN or BASIC"))
}

const FIELDS: [&str; 3] = ["owner", "members", "users"];

impl DeclarationFile {
    /// The declaration with each people field from this file or from `people`, the budget's
    /// table of the people file. A field in both, or an owner in neither, is a problem;
    /// without an owner there is no declaration.
    pub fn merge(
        self,
        file: &str,
        people_file: &str,
        people: Option<People>,
        problems: &mut Vec<Problem>,
    ) -> Option<Declaration> {
        let key = self.key;
        let people = people.unwrap_or_default();
        let here = [
            self.owner.is_some(),
            self.members.is_some(),
            self.users.is_some(),
        ];
        let there = [
            people.owner.is_some(),
            people.members.is_some(),
            people.users.is_some(),
        ];
        for ((field, here), there) in FIELDS.iter().zip(here).zip(there) {
            if here && there {
                problems.push(Problem {
                    file: file.to_owned(),
                    path: (*field).to_owned(),
                    message: format!(
                        "also given in {people_file} at {key}.{field}: give it in one file"
                    ),
                });
            }
        }
        let private = |name: String, path: String| PersonName::private(name, people_file, path);

        let owner = match (self.owner, people.owner) {
            (Some(name), _) => Some(PersonName::public(name)),
            (None, Some(name)) => Some(private(name, format!("{key}.owner"))),
            (None, None) => None,
        };
        let members = match (self.members, people.members) {
            (Some(names), _) => names.into_iter().map(PersonName::public).collect(),
            (None, Some(names)) => {
                let place =
                    |(at, name): (usize, String)| private(name, format!("{key}.members[{at}]"));
                names.into_iter().enumerate().map(place).collect()
            }
            (None, None) => Vec::new(),
        };
        let users = match (self.users, people.users) {
            (Some(users), _) => users.into_iter().map(UserFile::public).collect(),
            (None, Some(users)) => {
                let place = |(at, user): (usize, UserFile)| DeclaredUser {
                    user_name: private(user.user_name, format!("{key}.users[{at}].user_name")),
                    display_name: user
                        .display_name
                        .map(|name| private(name, format!("{key}.users[{at}].display_name"))),
                    role: user.role,
                };
                users.into_iter().enumerate().map(place).collect()
            }
            (None, None) => Vec::new(),
        };
        let Some(owner) = owner else {
            problems.push(Problem {
                file: file.to_owned(),
                path: "owner".to_owned(),
                message: "a budget has an owner: give it here or in the people file".to_owned(),
            });
            return None;
        };
        Some(Declaration {
            key,
            name: self.name,
            owner,
            members,
            enforce_amounts: self.enforce_amounts,
            users,
            accounts: self.accounts,
            category_groups: self.category_groups,
        })
    }
}

impl UserFile {
    fn public(self) -> DeclaredUser {
        DeclaredUser {
            user_name: PersonName::public(self.user_name),
            display_name: self.display_name.map(PersonName::public),
            role: self.role,
        }
    }
}
