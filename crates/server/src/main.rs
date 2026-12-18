//! `lfm-mirror`: serves the Last.fm API from a local copy.

use anyhow::Context as _;

use lfm_mirror::{App, Config, Jobs, app_router};
use lfm_store::Store;
use tracing_subscriber::EnvFilter;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    if std::env::args_os().nth(1).is_some() {
        return restore().await;
    }
    raise_open_files();
    let config = Config::from_env()?;
    tracing::info!(bind = %config.bind, db = %config.db.display(), "starting");
    if config.now.is_some() {
        tracing::warn!("LFM_NOW is set: the clock is frozen and sync is off (development only)");
    }
    if config.dev_key.is_some() {
        tracing::warn!(
            "LFM_DEV_API_KEY is set: a read-write development API key is active; unset it \
             outside development"
        );
    }
    if let Some(dir) = config.db.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let db = config.db.clone();
    let store = tokio::task::spawn_blocking(move || {
        Store::open_with(&db, config.db_readers, config.db_tuning)
    })
    .await?
    .with_context(|| format!("opening {}", config.db.display()))?;
    let app = App::new(store, &config).await?;
    if app.passthrough.is_none() {
        tracing::warn!(
            "LASTFM_API_KEYS is not set; catalogue methods need the caller's own Last.fm key \
             (error 16 without one), and only accounts with their own Last.fm key can sync"
        );
    }
    if config.lastfm_app().is_none() {
        tracing::info!(
            "LASTFM_API_SECRET is not set; Last.fm web auth and forwarded writes need an \
             account's own key"
        );
    }

    // Background jobs share the store with the dispatcher and stop on the same signal.
    let jobs = Jobs::start(&app, &config).await?;
    let maintenance = tokio::spawn(app.clone().maintain());
    let listener = tokio::net::TcpListener::bind(config.bind)
        .await
        .with_context(|| format!("binding {}", config.bind))?;
    lfm_mirror::serve::serve(listener, app_router(&app), shutdown_signal()).await;
    maintenance.abort();
    if let Some(jobs) = jobs {
        jobs.shutdown().await;
    }
    app.dispatcher.services().store.flush_key_usage().await?;
    tracing::info!("stopped");
    Ok(())
}
/// Lifts the soft limit on open files to the hard one: every client connection is a file, and
/// the common soft limit of 1024 made accepts fail at a few thousand connections. A failed
/// accept is retried after a pause by `axum::serve`, so hitting the limit never spins.
fn raise_open_files() {
    #[cfg(unix)]
    {
        use rustix::process::{Resource, getrlimit, setrlimit};
        let mut limit = getrlimit(Resource::Nofile);
        if limit.current < limit.maximum {
            limit.current = limit.maximum;
            if let Err(error) = setrlimit(Resource::Nofile, limit) {
                tracing::warn!(%error, "cannot raise the open file limit");
            }
        }
    }
}

async fn shutdown_signal() {
    let interrupt = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "cannot listen for Ctrl-C");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {},
        () = terminate => {},
    }
    tracing::info!("shutting down");
}

async fn restore() -> anyhow::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let usage = "usage: lfm-mirror restore BACKUP NEW_DATABASE";
    let (Some(command), Some(source), Some(target), None) =
        (args.next(), args.next(), args.next(), args.next())
    else {
        anyhow::bail!(usage);
    };
    anyhow::ensure!(command == "restore", usage);
    tokio::task::spawn_blocking(move || {
        lfm_store::restore_backup(source.as_ref(), target.as_ref())
    })
    .await??;
    tracing::info!("restored and verified database");
    Ok(())
}
