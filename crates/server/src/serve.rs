use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use axum::serve::ListenerExt;
use fgbudget_config::{Config, Environment, Rum};
use fgbudget_handlers::AppState;
use fgbudget_listener::Limits;
use fgbudget_telemetry::TracingRuntime;
use fgbudget_worker::{Control, Worker};
use tokio::net::TcpListener;

use crate::assets;
use crate::declared::reconcile_at_start;
use crate::lock::lock_data_dir;
use crate::shutdown::signal;
use crate::{
    Cli, Command, ConfigAction, DeclaredAction, DeclaredMode, app, check_config, logs,
    mint_dev_key, mint_dev_session, observe, run_backup, run_declared, run_restore, state,
};

/// Runs the parsed command line.
pub async fn run(cli: Cli) -> anyhow::Result<()> {
    let environment = Environment::read()?;
    let lookup = |key: &str| environment.get(key);
    match cli.command {
        Command::Serve(args) => {
            let (config, saved) =
                fgbudget_config::SavedConfig::open(args.into_overrides(), lookup)?;
            serve_with_settings(config, Some(Arc::new(saved))).await
        }
        Command::DevKey(args) => {
            let config = fgbudget_config::load(args.settings.into_overrides(), lookup)?;
            let key = if args.session {
                mint_dev_session(&config, &args.user).await?
            } else {
                mint_dev_key(&config, &args.user, args.read_only).await?
            };
            // The one line on standard output, so a script can capture it.
            println!("{key}");
            Ok(())
        }
        Command::Declared(args) => {
            let (settings, mode) = match args.action {
                DeclaredAction::Plan(settings) => (settings, DeclaredMode::Plan),
                DeclaredAction::Apply(settings) => (settings, DeclaredMode::Apply),
                DeclaredAction::Restore(args) => {
                    let config = fgbudget_config::load(args.settings.into_overrides(), lookup)?;
                    for line in run_restore(&config, &args.budget, &args.rows).await? {
                        println!("{line}");
                    }
                    return Ok(());
                }
            };
            let config = fgbudget_config::load(settings.into_overrides(), lookup)?;
            let plan = run_declared(&config, mode).await?;
            // One step a line on standard output; nothing when the server matches.
            print!("{plan}");
            // Rows left as a person has them are no drift: they go to standard error.
            for (budget, row) in plan.held() {
                eprintln!("{budget}: not applied: {row}");
            }
            Ok(())
        }
        Command::Backup(args) => {
            let config = fgbudget_config::load(args.settings.into_overrides(), lookup)?;
            // The one line on standard output: where the snapshot is.
            println!("{}", run_backup(&config, &args.to).await?.display());
            Ok(())
        }
        Command::Config(args) => {
            let ConfigAction::Check(settings) = args.action;
            // Standard output holds the settings alone, so it can be kept or compared.
            print!("{}", check_config(settings, lookup)?);
            Ok(())
        }
    }
}

/// What the router is handed: the state, reconciled with what is declared, and the worker
/// whose services the bridge handlers act through and whose runs the status page reports.
/// The worker is not started. Tests that serve the router in their own process start here.
pub async fn served_state(config: &Config) -> anyhow::Result<(AppState, Arc<Worker>)> {
    let state = state::build(config).await?;
    reconcile_at_start(config, &state).await;
    observe::keep_notices_pruned(state.db.clone(), config, state.observe.activity.clone());
    crate::proposals::keep(&state, config);
    crate::reference::keep(&state, config).await;
    crate::assistant::keep(&state);
    state::keep_unused_budgets_closed(config, Arc::clone(&state.budgets));
    // The same database and open budgets the handlers use, so a budget has one writer.
    let worker = Worker::from_config(
        config,
        state.db.clone(),
        Arc::clone(&state.budgets),
        Arc::clone(&state.recurring),
    )
    .context("could not set up bank sync, the inbox or received mail")?;
    let state = state.with_bridge(Arc::new(Control::new(Arc::clone(&worker))));
    observe::watch_worker(&state.observe.activity, Arc::clone(&worker));
    crate::mail::keep_filing_wishes(&state, &worker);
    Ok((state, worker))
}

/// Starts the server and returns once a requested shutdown has drained.
pub async fn serve(config: Config) -> anyhow::Result<()> {
    serve_with_settings(config, None).await
}

async fn serve_with_settings(
    config: Config,
    saved: Option<Arc<fgbudget_config::SavedConfig>>,
) -> anyhow::Result<()> {
    #[cfg(feature = "standalone-trailer")]
    assets::load()?;
    logs::start(&config.log);
    let log_feed = logs::feed(&config.log);
    // Before anything worth a span: the provider is installed here, or never.
    let mut telemetry = TracingRuntime::new(
        &config.tracing,
        env!("CARGO_PKG_VERSION"),
        option_env!("FGBUDGET_SOURCE_REVISION").or(option_env!("FORGE_CI_SOURCE_REVISION")),
    )
    .map_err(|error| anyhow::anyhow!("{error}"))?;
    tokio::fs::create_dir_all(&config.data_dir)
        .await
        .context("could not create the data directory")?;
    // Held until the server has drained: a budget has one writer.
    let _lock = lock_data_dir(&config.data_dir)?;
    let (mut state, worker) = served_state(&config).await?;
    state.config = saved;
    let log_store = state.observe.log_store.clone();
    let log_writer = log_store
        .zip(log_feed)
        .map(|(store, feed)| logs::write_store(&config.log, store, feed));
    let listener = TcpListener::bind(config.listen)
        .await
        .with_context(|| format!("could not bind the listener {}", config.listen))?;
    if !config.listen.ip().is_loopback() {
        tracing::warn!(
            listen = %config.listen,
            "the listener is plain HTTP off loopback; keep a TLS front before it"
        );
    }
    if config.dev_mode {
        tracing::warn!("dev_mode is on: `dev-key` mints API keys without a sign-in");
    }
    // Named by key, never by value: they still load so an old deployment keeps starting.
    if !config.retired.is_empty() {
        tracing::warn!(
            retired = %config.retired.join(","),
            "retired settings are set and do nothing: received mail ([mail]) reads receipts now"
        );
    }
    // The bound address, not the asked one: port 0 lets the kernel choose, and this says which.
    let bound = listener.local_addr().unwrap_or(config.listen);
    tracing::info!(
        listen = %bound,
        version = env!("CARGO_PKG_VERSION"),
        actual_version = %config.actual_version,
        tracing = %config.tracing.describe(),
        rum = %Rum::describe(config.rum.as_ref()),
        "fgbudget is serving"
    );
    log_features(&config, &worker);
    // The embedded bundle only: one on disk changes under the server.
    if config.http.compression && config.ui_dir.is_none() {
        assets::warm(usize::from(config.http.compression_min_bytes));
    }
    // Small answers leave at once instead of waiting for more to send with them.
    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            tracing::debug!(%error, "could not set TCP_NODELAY on a connection");
        }
    });
    let limits = Limits {
        header_read_timeout: Duration::from_secs(config.http.header_read_timeout_secs),
        keep_alive_timeout: Duration::from_secs(config.http.keep_alive_timeout_secs),
        max_connections: config.http.max_connections,
    };
    let router = app(state, config.ui_dir);
    let running = config.bridge.worker.enabled.then(|| worker.start());
    let started = std::time::Instant::now();
    let stop = async {
        signal().await;
        tracing::info!("shutdown requested: open requests finish, then the worker's step");
    };
    fgbudget_listener::serve(listener, router, limits, stop).await;
    if let Some(running) = running {
        running.shutdown().await;
    }
    tracing::info!(
        uptime_secs = started.elapsed().as_secs(),
        "fgbudget stopped"
    );
    // After the last line, so the stored log ends where the printed one does.
    if let Some(writer) = log_writer {
        writer.shutdown().await;
    }
    // Flushes the spans still queued, within its own time limit.
    telemetry.shutdown();
    Ok(())
}

/// Says once, at start, which optional parts run and how the log itself is set. Switches,
/// thresholds and the model's name: never an address, a path or a credential.
fn log_features(config: &Config, worker: &Worker) {
    let features = worker.features();
    tracing::info!(
        worker = config.bridge.worker.enabled,
        openid = config.openid.is_some(),
        bank_sync = features.bank_sync,
        categorizer = features.categorizer,
        model = features.model.as_deref(),
        auto_apply = features.auto_apply,
        mail = features.mail,
        reference = features.reference,
        backups = features.backups,
        proposals = config.proposals.enabled,
        recurring = config.recurring.enabled,
        assistant = config.assistant.is_some(),
        assistant_model = config
            .assistant
            .as_ref()
            .map(|it| it.endpoint.model.as_str()),
        mcp = config.mcp.enabled,
        declared = config.declared_dir.is_some(),
        log_level = config.log.level.as_str(),
        log_store = config.log.store_enabled,
        slow_request_ms = config.log.slow_request_ms,
        slow_query_ms = config.log.slow_query_ms,
        slow_outbound_ms = config.log.slow_outbound_ms,
        "features"
    );
}
