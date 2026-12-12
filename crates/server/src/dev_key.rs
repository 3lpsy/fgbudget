use anyhow::{Context, anyhow, bail, ensure};
use chrono::Utc;
use clap::Args;
use fgbudget_auth::{Identity, Sessions, admit};
use fgbudget_config::{Config, UserCreationMode};
use fgbudget_orm::{DbConnection, user};
use fgbudget_queries::{NewApiKey, insert_api_key};

use crate::state::DATABASE_FILE;

/// What the minted key is listed as.
const KEY_NAME: &str = "dev-key";

#[derive(Debug, Args)]
pub struct DevKeyArgs {
    /// The user the key acts as. Created if absent: the first user becomes the owner.
    #[arg(long, value_name = "NAME")]
    pub user: String,
    /// Mint a key that may only read.
    #[arg(long, conflicts_with = "session")]
    pub read_only: bool,
    /// Mint a session token instead, as a sign-in leaves one: it may mint keys and sign out.
    #[arg(long)]
    pub session: bool,
    #[command(flatten)]
    pub settings: crate::ServeArgs,
}

/// Opens the database of a development server and admits the user as a first sign-in would:
/// the first user is the owner and an admin, later ones BASIC. The only way in that skips the
/// OpenID provider, so it is refused unless the config file says `dev_mode = true`.
async fn dev_user(config: &Config, user_name: &str) -> anyhow::Result<(DbConnection, user::Model)> {
    ensure!(
        config.dev_mode,
        "dev-key is for development servers: it needs dev_mode = true in the config file"
    );
    tokio::fs::create_dir_all(&config.data_dir)
        .await
        .context("could not create the data directory")?;
    // No data-directory lock: only rows in server.db are written, and SQLite locks those.
    let db = fgbudget_migrations::connect(&config.data_dir.join(DATABASE_FILE))
        .await
        .context("could not open the server database")?;
    let identity = Identity {
        user_name: user_name.to_owned(),
        name: None,
        email: None,
    };
    let Some(user) = admit(&db, UserCreationMode::Login, identity).await? else {
        bail!("the user is disabled");
    };
    Ok((db, user))
}

/// Mints an API key for a user without a sign-in, for a test setup that has no browser.
pub async fn mint_dev_key(
    config: &Config,
    user_name: &str,
    read_only: bool,
) -> anyhow::Result<String> {
    let (db, user) = dev_user(config, user_name).await?;
    let minted = fgbudget_api_keys::mint()
        .map_err(|error| anyhow!("the system random generator failed: {error}"))?;
    let key = NewApiKey {
        user_id: user.id,
        name: KEY_NAME.to_owned(),
        key_hash: minted.hash,
        prefix: minted.prefix,
        read_only,
    };
    if insert_api_key(&db, key, Utc::now()).await?.is_none() {
        bail!("the user already has the most keys a user may keep");
    }
    db.close().await?;
    Ok(minted.secret)
}

/// Signs a user in without a provider and returns the session token, for a test that needs
/// what only a session may do. It ends by the config's `token_expiration`, as any session.
pub async fn mint_dev_session(config: &Config, user_name: &str) -> anyhow::Result<String> {
    let (db, user) = dev_user(config, user_name).await?;
    let sessions = Sessions::new(db.clone(), config.auth.token_expiration);
    let token = sessions.create(&user.id, None, Utc::now()).await?;
    db.close().await?;
    Ok(token)
}
