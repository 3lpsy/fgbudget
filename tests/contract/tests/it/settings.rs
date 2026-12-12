//! SettingsApi: the budget's members, the caller's API keys and about.
use fgbudget_contract::Household;
use fgbudget_webui_model::{
    ApiKeyInput, BackendError, BudgetApi, Member, Role, SessionApi, SettingsApi,
};

fn key_named(name: &str, read_only: bool) -> ApiKeyInput {
    ApiKeyInput {
        name: name.to_owned(),
        read_only,
    }
}

#[tokio::test]
async fn contract_server_settings_keep_credential_values_out_of_the_client() {
    let household = Household::start().await;
    let admin = household.session("ada").await;
    let before = admin.server_config().await.unwrap();
    let after = admin
        .update_server_config(fgbudget_webui_model::ServerConfigInput {
            revision: before.revision,
            changes: std::collections::BTreeMap::from([
                ("FGBUDGET_INBOX_SURE_CONFIDENCE".into(), Some("84".into())),
                (
                    "FGBUDGET_MAIL_AI_API_KEY_FILE".into(),
                    Some("/private/contract-secret".into()),
                ),
            ]),
        })
        .await
        .unwrap();
    let read = admin.server_config().await.unwrap();
    assert_eq!(read, after);
    let secret = read
        .entries
        .iter()
        .find(|entry| entry.key == "FGBUDGET_MAIL_AI_API_KEY_FILE")
        .unwrap();
    assert!(secret.active.is_none() && secret.next.is_none() && secret.saved.is_none());
    assert_eq!(secret.next_set, Some(true));
    let sure = read
        .entries
        .iter()
        .find(|entry| entry.key == "FGBUDGET_INBOX_SURE_CONFIDENCE")
        .unwrap();
    assert_eq!(sure.kind, fgbudget_webui_model::SettingKind::Integer);
    assert!(sure.min.is_some() && sure.max.is_some() && sure.editable);
    // A refused value names its setting, for this one write; nothing was saved.
    let refused = admin
        .update_server_config(fgbudget_webui_model::ServerConfigInput {
            revision: read.revision,
            changes: std::collections::BTreeMap::from([(
                "FGBUDGET_INBOX_SURE_CONFIDENCE".into(),
                Some("many".into()),
            )]),
        })
        .await
        .unwrap_err();
    assert!(
        matches!(&refused, BackendError::InvalidField { field, .. } if field == "FGBUDGET_INBOX_SURE_CONFIDENCE"),
        "{refused:?}"
    );
    assert_eq!(admin.server_config().await.unwrap(), read);
    let key = household.key("ada", false).await;
    assert_eq!(
        key.server_config().await.unwrap_err(),
        BackendError::Forbidden
    );
    let proposals = admin.proposal_settings().await.unwrap();
    assert!(!proposals.enabled);
    assert_eq!(proposals.expire_days, 14);
    let recurring = admin.recurring_settings().await.unwrap();
    assert!(!recurring.enabled);
    assert_eq!(recurring.history_days, 800);
}

#[tokio::test]
async fn contract_about_is_public_and_names_a_development_server() {
    let household = Household::start().await;
    let about = household.anonymous().about().await.unwrap();
    assert!(about.dev_mode);
    assert!(!about.version.is_empty());
}

#[tokio::test]
async fn contract_members_lists_the_owner_as_you() {
    let (household, client, _budget) = Household::with_budget().await;
    let me = client.session().await.unwrap().user;
    let expected = Member {
        user_id: me.id,
        display_name: "ada".to_owned(),
        role: Role::Owner,
        is_you: true,
    };
    assert_eq!(client.members().await.unwrap(), vec![expected]);

    let nobody = household.anonymous().members().await;
    assert_eq!(nobody.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_members_of_a_budget_not_yours_is_not_found() {
    let (household, _owner, home) = Household::with_budget().await;
    let stranger = household.key("ben", false).await;
    stranger.open_budget(&home.id);
    let refused = stranger.members().await;
    assert_eq!(refused.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_api_key_is_minted_listed_used_and_revoked() {
    let household = Household::start().await;
    let signed_in = household.session("ada").await;
    assert_eq!(signed_in.api_keys().await.unwrap(), vec![]);

    let made = signed_in
        .create_api_key(key_named("Home dashboard", true))
        .await
        .unwrap();
    assert_eq!(made.key.name, "Home dashboard");
    assert!(made.key.read_only && made.key.id > 0);
    assert_eq!(made.key.last_used_at, None);
    assert_eq!(made.key.revoked_at, None);
    assert!(made.secret.starts_with("fgb_"));
    assert!(made.secret.starts_with(&made.key.prefix));
    assert!(made.secret.len() > made.key.prefix.len());
    let now = signed_in.clock().now;
    assert!((made.key.created_at - now).abs() <= 60);
    assert_eq!(signed_in.api_keys().await.unwrap(), vec![made.key.clone()]);

    // The secret is a credential of its own, with the access it was minted with.
    let holder = household.anonymous().with_token(made.secret.clone());
    let session = holder.session().await.unwrap();
    assert!(!session.can_write);
    assert_eq!(session.user.display_name, "ada");

    signed_in.revoke_api_key(made.key.id).await.unwrap();
    assert_eq!(signed_in.api_keys().await.unwrap(), vec![]);
    let revoked = holder.session().await;
    assert_eq!(revoked.unwrap_err(), BackendError::Unauthenticated);
    let again = signed_in.revoke_api_key(made.key.id).await;
    assert_eq!(again.unwrap_err(), BackendError::NotFound);
}

#[tokio::test]
async fn contract_api_keys_are_minted_and_revoked_by_a_session_only() {
    let household = Household::start().await;
    let key = household.key("ada", false).await;
    let listed = key.api_keys().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert!(!listed[0].read_only);

    let minted = key.create_api_key(key_named("Journey script", true)).await;
    assert_eq!(minted.unwrap_err(), BackendError::Forbidden);
    let revoked = key.revoke_api_key(listed[0].id).await;
    assert_eq!(revoked.unwrap_err(), BackendError::Forbidden);
    assert_eq!(key.api_keys().await.unwrap().len(), 1);

    let nobody = household.anonymous();
    let refused = nobody.api_keys().await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
    let refused = nobody.create_api_key(key_named("Journey script", true));
    assert_eq!(refused.await.unwrap_err(), BackendError::Unauthenticated);
    let refused = nobody.revoke_api_key(listed[0].id).await;
    assert_eq!(refused.unwrap_err(), BackendError::Unauthenticated);
}

#[tokio::test]
async fn contract_api_key_input_and_ids_are_checked() {
    let household = Household::start().await;
    let ada_key = household.key("ada", false).await;
    let hers = ada_key.api_keys().await.unwrap()[0].id;
    let signed_in = household.session("ada").await;

    let blank = signed_in.create_api_key(key_named("   ", true)).await;
    let blank = blank.unwrap_err();
    assert!(matches!(blank, BackendError::Invalid(_)), "{blank:?}");
    let zero = signed_in.revoke_api_key(0).await.unwrap_err();
    assert!(matches!(zero, BackendError::Invalid(_)), "{zero:?}");
    let unknown = signed_in.revoke_api_key(999_999).await;
    assert_eq!(unknown.unwrap_err(), BackendError::NotFound);

    // Someone else's key answers as one that does not exist.
    let other = household.session("ben").await;
    let theirs = other.revoke_api_key(hers).await;
    assert_eq!(theirs.unwrap_err(), BackendError::NotFound);
    assert_eq!(signed_in.api_keys().await.unwrap().len(), 1);
}
