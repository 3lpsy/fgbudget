use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use fgbudget_auth::{ClientAddressHeader, FailureLimiter, PublicUrl};
use fgbudget_config::{Config, Storage, read_secret_file};
use fgbudget_extractors::{ScopeSettings, SessionCookie};
use fgbudget_handlers::{AppState, OpenIdSignIn, PageLimits, SignInSettings};
use fgbudget_handlers_proposals::Filing;
use fgbudget_oidc::{OidcClient, OidcSettings, Timeouts};
use fgbudget_open_budgets::Registry;
use fgbudget_sqlite::{Synchronous, Tuning, set_tuning};
use fgbudget_trace_context::{Operation, operation_result};

/// The server database's file inside the data directory.
pub(crate) const DATABASE_FILE: &str = "server.db";

/// Opens the database, migrating it, and builds what the handlers share. Everything a setting
/// names is read here, so a bad secret or CA file stops the start and not the first sign-in.
pub(crate) async fn build(config: &Config) -> anyhow::Result<AppState> {
    tune(&config.storage);
    let path = config.data_dir.join(DATABASE_FILE);
    let db = operation_result(
        Operation::StartupMigrations,
        fgbudget_migrations::connect(&path),
    )
    .await
    .context("could not open the server database")?;
    let client_address_header = config
        .client_address_header
        .as_deref()
        .map(ClientAddressHeader::new)
        .transpose()?;
    let openid = openid(config)?;
    if openid.is_none() {
        tracing::warn!("no OpenID provider is configured: nobody can sign in");
    }
    let settings = SignInSettings {
        token_expiration: config.auth.token_expiration,
        user_creation_mode: config.auth.user_creation_mode,
        client_address_header,
        openid,
        limiter: FailureLimiter::new(
            i64::try_from(config.auth.sign_in_window_secs).unwrap_or(i64::MAX),
            config.auth.sign_in_max_failures,
        ),
    };
    let scope = ScopeSettings {
        default_budget: config.default_budget.clone(),
        timezone: config.timezone,
        locale: config.locale.clone(),
        views: config.views,
    };
    let pages = PageLimits {
        default_size: config.api.default_page_size,
        max_size: config.api.max_page_size,
    };
    let merge = fgbudget_handlers::MergeLimits {
        tolerance_percent: config.bridge.merge.amount_tolerance_percent,
        window_days: config.bridge.merge.window_days,
    };
    // The cookie follows `public_url` alone: a server without a provider can have one too.
    let public_url = config.public_url.as_deref();
    let public_url = public_url.map(PublicUrl::parse).transpose()?;
    let observe = crate::observe::build(config).await?;
    let assistant = crate::assistant::build(config)?;
    let mut state = AppState::new(
        env!("CARGO_PKG_VERSION"),
        &config.actual_version,
        db,
        &config.data_dir,
        settings,
        Arc::new(Filing),
    );
    if let Some(assistant) = assistant {
        state = state.with_assistant(assistant);
    }
    Ok(state
        .with_session_cookie(SessionCookie::new(public_url.as_ref()))
        .with_scope(scope)
        .with_dev_mode(config.dev_mode)
        .with_pages(pages)
        .with_http(config.http)
        .with_open_budgets(config.storage.open_budgets, idle_close(&config.storage))
        .with_merge(merge)
        .with_bulk_max_items(config.bridge.bulk.max_items)
        .with_proposals(crate::proposals::settings(config))
        .with_recurring(crate::recurring::settings(config))
        .with_mcp(config.mcp.clone())
        .with_consent(consent(config)?)
        .with_observe(observe))
}

/// Sets how every SQLite file is opened, before the first one is. The first call decides
/// for the whole process.
fn tune(storage: &Storage) {
    let synchronous = if storage.sync_every_commit {
        Synchronous::Full
    } else {
        Synchronous::Normal
    };
    set_tuning(Tuning {
        synchronous,
        cache_mib: storage.cache_mib,
        mmap_mib: storage.mmap_mib,
        busy_timeout: Duration::from_millis(storage.busy_timeout_ms),
    });
}

/// How long an unused budget stays open; none when `storage.idle_close_secs` is 0.
pub(crate) fn idle_close(storage: &Storage) -> Option<Duration> {
    (storage.idle_close_secs > 0).then(|| Duration::from_secs(storage.idle_close_secs))
}

/// The provider's client, with the secret read from its file. The provider is not contacted.
fn openid(config: &Config) -> anyhow::Result<Option<OpenIdSignIn>> {
    let (Some(openid), Some(public_url)) = (&config.openid, &config.public_url) else {
        return Ok(None);
    };
    let secret = read_secret_file("openid.client_secret_file", &openid.client_secret_file)?;
    let public_url = PublicUrl::parse(public_url)?;
    let client = OidcClient::new(OidcSettings {
        issuer: &openid.issuer,
        client_id: &openid.client_id,
        client_secret: secret.expose(),
        redirect_uri: &public_url.callback(),
        ca_file: openid.ca_file.as_deref(),
        timeouts: Timeouts {
            connect: Duration::from_secs(openid.connect_timeout_secs),
            request: Duration::from_secs(openid.request_timeout_secs),
        },
    })
    .context("could not set up the OpenID client")?;
    let client = if let Some(oauth) = &config.mcp.oauth {
        let secret = read_secret_file("mcp.oauth_client_secret_file", &oauth.client_secret_file)?;
        client.with_introspection(&oauth.client_id, secret.expose())?
    } else {
        client
    };
    Ok(Some(OpenIdSignIn { public_url, client }))
}

fn consent(config: &Config) -> anyhow::Result<Option<fgbudget_mcp_grants::ConsentServer>> {
    let Some(consent) = &config.mcp.consent else {
        return Ok(None);
    };
    let openid = config
        .openid
        .as_ref()
        .context("MCP consent requires an OpenID provider")?;
    let public = PublicUrl::parse(
        config
            .public_url
            .as_deref()
            .context("MCP consent requires the HTTPS public URL")?,
    )?;
    anyhow::ensure!(
        public.origin().starts_with("https://"),
        "MCP consent requires a public HTTPS origin"
    );
    let oauth = config
        .mcp
        .oauth
        .as_ref()
        .context("MCP consent requires introspection")?;
    let secret = read_secret_file(
        "mcp.consent_upstream_secret_file",
        &consent.upstream_secret_file,
    )?;
    let introspection =
        read_secret_file("mcp.oauth_client_secret_file", &oauth.client_secret_file)?;
    let provider = OidcClient::new(OidcSettings {
        issuer: &openid.issuer,
        client_id: &consent.upstream_id,
        client_secret: secret.expose(),
        redirect_uri: &format!("{}/mcp/oauth/upstream", public.origin()),
        ca_file: openid.ca_file.as_deref(),
        timeouts: Timeouts {
            connect: Duration::from_secs(openid.connect_timeout_secs),
            request: Duration::from_secs(openid.request_timeout_secs),
        },
    })?
    .with_introspection(&oauth.client_id, introspection.expose())?;
    Ok(Some(fgbudget_mcp_grants::ConsentServer::new(provider)))
}

/// Closes the budgets nobody has used for the idle time, for as long as the server runs: an
/// open budget holds a connection and its page cache.
pub(crate) fn keep_unused_budgets_closed(config: &Config, budgets: Arc<Registry>) {
    let Some(idle) = idle_close(&config.storage) else {
        return;
    };
    // Often enough that a budget closes within a quarter over its idle time.
    let every = (idle / 4).clamp(Duration::from_secs(1), Duration::from_secs(60));
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval(every);
        loop {
            ticks.tick().await;
            let closed = budgets.close_unused().await;
            if closed > 0 {
                tracing::debug!(closed, "unused budgets closed");
            }
        }
    });
}
