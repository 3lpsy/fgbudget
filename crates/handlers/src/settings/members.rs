use fgbudget_auth::Actor;
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::list_file_users;
use fgbudget_wire::{MemberData, MemberRole};
use fgbudget_wire_meta::{ApiError, ResponseData};

use crate::session::shown_name;

/// Who may open the budget: its owner first, then the people it was shared with. An admin
/// who opens it without either is not a member and is not listed.
pub async fn handle(
    db: &DbConnection,
    actor: &Actor,
    file: &file::Model,
) -> Result<ResponseData<Vec<MemberData>>, ApiError> {
    let mut users = list_file_users(db, std::slice::from_ref(file)).await?;
    let mut people = users.remove(&file.id).unwrap_or_default();
    // Stable: the shared-with keep their order behind the owner.
    people.sort_by_key(|person| !person.is_owner);
    let members = people.into_iter().map(|person| MemberData {
        is_you: person.user.id == actor.user_id,
        display_name: shown_name(person.user.display_name.as_deref(), &person.user.user_name),
        role: if person.is_owner {
            MemberRole::Owner
        } else {
            MemberRole::Member
        },
        user_id: person.user.id,
    });
    Ok(ResponseData::from_data(members.collect()))
}
