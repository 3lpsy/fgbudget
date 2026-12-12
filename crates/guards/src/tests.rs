use chrono::Utc;
use fgbudget_auth::{Actor, Via};
use fgbudget_orm::session::AuthMethod;
use fgbudget_orm::user::{self, Role};
use fgbudget_orm::{DbConnection, file};
use fgbudget_queries::{NewUser, grant_file_access, insert_user};
use sea_orm::{ActiveModelTrait, ActiveValue::Set};

use crate::{
    GuardError, ensure_admin, ensure_file_administrator, ensure_file_reader, ensure_session,
};

async fn user(db: &DbConnection, name: &str, role: Role) -> user::Model {
    let new = NewUser {
        user_name: name.to_owned(),
        display_name: None,
        role,
        enabled: true,
        is_owner: false,
    };
    insert_user(db, new).await.unwrap()
}

fn session(user: &user::Model) -> Actor {
    let via = Via::Session {
        auth_method: AuthMethod::Openid,
        token_hash: "0".repeat(64),
        expires_at: None,
    };
    Actor::new(user.clone(), via)
}

#[tokio::test]
async fn a_file_opens_for_its_owner_an_admin_and_those_it_was_given_to() {
    let dir = tempfile::tempdir().unwrap();
    let db = fgbudget_migrations::connect(&dir.path().join("server.db"))
        .await
        .unwrap();
    let owner = user(&db, "owner", Role::Basic).await;
    let admin = user(&db, "admin", Role::Admin).await;
    let friend = user(&db, "friend", Role::Basic).await;
    let stranger = user(&db, "stranger", Role::Basic).await;
    let now = Utc::now();
    let row = file::ActiveModel {
        id: Set("file-1".to_owned()),
        group_id: Set(None),
        sync_version: Set(Some(2)),
        encrypt_meta: Set(None),
        name: Set("Household".to_owned()),
        owner_id: Set(owner.id.clone()),
        deleted: Set(false),
        created_at: Set(now),
        updated_at: Set(now),
    };
    let file = row.insert(&db).await.unwrap();
    grant_file_access(&db, &file.id, &friend.id).await.unwrap();

    for (who, administers, reads) in [
        (&owner, true, true),
        (&admin, true, true),
        (&friend, false, true),
        (&stranger, false, false),
    ] {
        let actor = session(who);
        let name = &who.user_name;
        assert_eq!(
            ensure_file_administrator(&actor, &file).is_ok(),
            administers,
            "{name}"
        );
        let read = ensure_file_reader(&db, &actor, &file).await;
        assert_eq!(read.is_ok(), reads, "{name}");
        assert!(reads || matches!(read, Err(GuardError::Denied(_))));
    }

    assert!(ensure_admin(&session(&admin)).is_ok());
    assert!(ensure_admin(&session(&owner)).is_err());
    let via = Via::ApiKey {
        id: 1,
        read_only: false,
    };
    assert!(ensure_session(&Actor::new(admin, via)).is_err());
    assert!(ensure_session(&session(&owner)).is_ok());
}
