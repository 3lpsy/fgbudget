//! The settings page's answers: people, keys, the categorizer, the version.
use async_trait::async_trait;

use crate::backend::FixtureBackend;
use crate::config::{apply, seed};
use crate::seed::clock;
use crate::state::{Outcome, clean_name};
use fgbudget_webui_model::{
    About, ApiKey, ApiKeyCreated, ApiKeyInput, BackendError, Categorizer, Features, Locale,
    McpGrant, McpPolicy, Member, Role, ServerStatus, SettingsApi, Views,
};

const ALPHABET: &[u8] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// A key that looks like one. Not random: the fixture guards nothing.
fn pretend_secret(seed: u64) -> String {
    let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let body: String = (0..40)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            char::from(ALPHABET[usize::try_from(state % 32).unwrap_or(0)])
        })
        .collect();
    format!("fgb_{body}")
}

fn member(id: &str, name: &str, role: Role, is_you: bool) -> Member {
    Member {
        user_id: id.into(),
        display_name: name.into(),
        role,
        is_you,
    }
}

#[async_trait(?Send)]
impl SettingsApi for FixtureBackend {
    async fn server_config(&self) -> Outcome<fgbudget_webui_model::ServerConfigData> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        Ok(self.config.borrow_mut().get_or_insert_with(seed).clone())
    }
    async fn update_server_config(
        &self,
        input: fgbudget_webui_model::ServerConfigInput,
    ) -> Outcome<fgbudget_webui_model::ServerConfigData> {
        let mut config = self.server_config().await?;
        apply(&mut config, &input)?;
        self.config.replace(Some(config.clone()));
        Ok(config)
    }

    async fn recurring_settings(&self) -> Outcome<fgbudget_webui_model::RecurringSettings> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        Ok(fgbudget_webui_model::RecurringSettings {
            enabled: self.has_features,
            history_days: 800,
            min_occurrences: 3,
            date_drift_days: 4,
            amount_tolerance_percent: 15,
            missed_grace_days: 5,
            max_suggestions: 100,
        })
    }
    async fn proposal_settings(&self) -> Outcome<fgbudget_webui_model::ProposalSettings> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        Ok(fgbudget_webui_model::ProposalSettings {
            enabled: self.has_features,
            expire_days: 14,
            retention_days: 90,
            max_pending: 200,
            api_keys_may_approve: false,
        })
    }
    async fn members(&self) -> Outcome<Vec<Member>> {
        self.read(|_| {
            Ok(vec![
                member("user-sam", "Sam", Role::Owner, !self.is_member),
                member("user-alex", "Alex", Role::Member, self.is_member),
            ])
        })
    }

    async fn api_keys(&self) -> Outcome<Vec<ApiKey>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        Ok(self
            .keys
            .borrow()
            .iter()
            .rev()
            .filter(|key| key.revoked_at.is_none())
            .cloned()
            .collect())
    }

    async fn create_api_key(&self, input: ApiKeyInput) -> Outcome<ApiKeyCreated> {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        let name = clean_name(&input.name)?;
        let mut keys = self.keys.borrow_mut();
        let id = keys.iter().map(|key| key.id).max().unwrap_or(0) + 1;
        let secret = pretend_secret(id.unsigned_abs());
        let key = ApiKey {
            id,
            name,
            prefix: secret.chars().take(8).collect(),
            read_only: input.read_only,
            created_at: clock().now,
            last_used_at: None,
            revoked_at: None,
        };
        keys.push(key.clone());
        Ok(ApiKeyCreated { key, secret })
    }

    async fn revoke_api_key(&self, id: i64) -> Outcome {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        let mut keys = self.keys.borrow_mut();
        let key = keys
            .iter_mut()
            .find(|key| key.id == id && key.revoked_at.is_none())
            .ok_or(BackendError::NotFound)?;
        key.revoked_at = Some(clock().now);
        Ok(())
    }

    async fn mcp_policy(&self) -> Outcome<McpPolicy> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        let enabled = self.has_features;
        Ok(McpPolicy {
            enabled,
            endpoint_path: "/mcp".into(),
            api_keys: enabled,
            oauth: enabled,
            consent: enabled,
            allow_proposals: enabled,
            allow_writes: false,
            can_manage_grants: self.can_write,
        })
    }

    async fn mcp_grants(&self) -> Outcome<Vec<McpGrant>> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        self.ensure_writer()?;
        Ok(self.grants.borrow().clone())
    }

    async fn revoke_mcp_grant(&self, id: &str) -> Outcome {
        self.ensure_signed_in()?;
        self.ensure_writer()?;
        let mut grants = self.grants.borrow_mut();
        let index = grants
            .iter()
            .position(|g| g.id == id)
            .ok_or(BackendError::NotFound)?;
        grants.remove(index);
        Ok(())
    }

    async fn categorizer(&self) -> Outcome<Categorizer> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        Ok(Categorizer {
            enabled: self.has_features,
            model: self.has_features.then(|| "local-small".to_owned()),
            sure_confidence: 80,
            auto_apply: false,
            auto_apply_confidence: 90,
        })
    }

    async fn about(&self) -> Outcome<About> {
        let is_on = self.has_features;
        Ok(About {
            version: self.server_version.into(),
            dev_mode: false,
            features: Features {
                worker: is_on,
                bank_sync: is_on,
                categorizer: is_on,
                auto_apply: false,
                proposals: is_on,
                recurring: is_on,
                mail: is_on,
                reference: is_on,
                assistant: is_on,
                mcp: is_on,
                ..Features::default()
            },
            locale: Locale::default(),
            views: Views::default(),
        })
    }

    async fn rum_config(&self) -> Outcome<fgbudget_webui_model::RumConfig> {
        Ok(fgbudget_webui_model::RumConfig::default())
    }

    async fn locale(&self) -> Outcome<Locale> {
        self.open_locale()
    }

    async fn status(&self) -> Outcome<ServerStatus> {
        self.ensure_signed_in()?;
        self.ensure_data_available()?;
        Ok(crate::observe::status(self.has_features))
    }
}
