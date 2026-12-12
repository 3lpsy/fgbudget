use std::collections::HashMap;

use fgbudget_orm::{file, file_access, user};
use sea_orm::{
    ColumnTrait, Condition, ConnectionTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect,
};

use crate::QueryError;
use crate::validate::is_id;

/// Upstream's cap on one file list.
pub const MAX_LISTED_FILES: u64 = 1000;

/// A user who may open a file: someone it was given to, or its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileUser {
    pub user: user::Model,
    pub is_owner: bool,
}

/// The files a user sees, tombstones left out: every file for an admin (`sees_all`), else the
/// ones they own or were given. Oldest first.
pub async fn list_visible_files<C: ConnectionTrait>(
    db: &C,
    user_id: &str,
    sees_all: bool,
) -> Result<Vec<file::Model>, QueryError> {
    if !is_id(user_id) {
        return Ok(Vec::new());
    }
    let mut query = file::Entity::find().filter(file::Column::Deleted.eq(false));
    if !sees_all {
        let given: Vec<String> = file_access::Entity::find()
            .filter(file_access::Column::UserId.eq(user_id))
            .limit(MAX_LISTED_FILES)
            .all(db)
            .await?
            .into_iter()
            .map(|row| row.file_id)
            .collect();
        let mine = Condition::any()
            .add(file::Column::OwnerId.eq(user_id))
            .add(file::Column::Id.is_in(given));
        query = query.filter(mine);
    }
    Ok(query
        .order_by_asc(file::Column::CreatedAt)
        .order_by_asc(file::Column::Id)
        .limit(MAX_LISTED_FILES)
        .all(db)
        .await?)
}

/// Who may open each file, by file id, in upstream's order: the users it was given to, then its
/// owner. Two queries whatever the number of files, which a list holds up to a thousand of.
pub async fn list_file_users<C: ConnectionTrait>(
    db: &C,
    files: &[file::Model],
) -> Result<HashMap<String, Vec<FileUser>>, QueryError> {
    let ids: Vec<&str> = files.iter().map(|file| file.id.as_str()).collect();
    let owner_ids: Vec<&str> = files.iter().map(|file| file.owner_id.as_str()).collect();
    let given = file_access::Entity::find()
        .filter(file_access::Column::FileId.is_in(ids))
        .find_also_related(user::Entity)
        .order_by_asc(user::Column::CreatedAt)
        .order_by_asc(user::Column::Id)
        .all(db)
        .await?;
    let owners: HashMap<String, user::Model> = user::Entity::find()
        .filter(user::Column::Id.is_in(owner_ids))
        .all(db)
        .await?
        .into_iter()
        .map(|user| (user.id.clone(), user))
        .collect();
    let mut users: HashMap<String, Vec<FileUser>> = HashMap::new();
    for (access, user) in given {
        if let Some(user) = user {
            let entry = users.entry(access.file_id).or_default();
            entry.push(FileUser {
                user,
                is_owner: false,
            });
        }
    }
    for file in files {
        if let Some(owner) = owners.get(&file.owner_id) {
            let entry = users.entry(file.id.clone()).or_default();
            entry.push(FileUser {
                user: owner.clone(),
                is_owner: true,
            });
        }
    }
    Ok(users)
}
