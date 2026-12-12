use std::collections::HashMap;

use fgbudget_actual_wire::FileUser;
use fgbudget_queries::FileUser as Found;

/// `usersWithAccess` of one file, taken out of what one query found for many.
pub(crate) fn users_with_access(
    found: &mut HashMap<String, Vec<Found>>,
    file_id: &str,
) -> Vec<FileUser> {
    let users = found.remove(file_id).unwrap_or_default();
    let listed = users.into_iter().map(|found| FileUser {
        user_id: found.user.id,
        display_name: found.user.display_name,
        user_name: found.user.user_name,
        owner: found.is_owner,
    });
    listed.collect()
}
