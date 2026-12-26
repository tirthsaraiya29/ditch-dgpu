mod auth;
mod config_store;
mod routes;
mod state;

use anyhow::Result;
use auth::AuthStore;
use clap::Parser;
use ditch_core::{NativeEngine, SessionStore, TelemetryCollector, ToolExecutor};
use state::{AppState, RuntimeConfig};
use std::{collections::HashMap, net::SocketAddr, path::PathBuf, sync::Arc, time::Instant};
use tokio::sync::{broadcast, Mutex, RwLock};

#[derive(Parser)]
#[command(
    name = "ditchd",
    version,
    about = "Ditch dGPU local control-plane daemon"
)]
struct Args {
    #[arg(long, default_value = "127.0.0.1:4190")]
    listen: String,
    #[arg(long)]
    project: Option<PathBuf>,
    #[arg(long)]
    model: Option<String>,
    #[arg(long)]
    models_dir: Option<PathBuf>,
    #[arg(long)]
    static_dir: Option<PathBuf>,
    #[arg(long)]
    print_pair_code: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let project = args
        .project
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let store = SessionStore::default_location()?;
    let tools = ToolExecutor::new(&project)?;
    let config_path = config_store::config_path(store.root());
    let (loaded_cfg, config_warning) = config_store::load_config_with_warning(&config_path);
    let mut cfg = loaded_cfg.unwrap_or_else(RuntimeConfig::from_env);
    if let Some(model) = args.model {
        cfg.model = model;
    }
    if let Some(models_dir) = args.models_dir {
        let canonical = std::fs::canonicalize(&models_dir).unwrap_or(models_dir);
        cfg.models_dir = Some(canonical.display().to_string());
    }
    let (engine, init_engine_error) = match NativeEngine::new_with_options(
        cfg.dory_loops,
        &cfg.power_mode,
        &cfg.engine_backend,
        Some(cfg.memory_reserve_mb),
        cfg.ssd_offload,
    ) {
        Ok(eng) => (Some(Arc::new(eng)), None),
        Err(err) => {
            let msg = format!("{err:#}");
            eprintln!("ditchd: failed to initialize engine: {msg}");
            (None, Some(msg))
        }
    };
    let last_engine_error = Arc::new(RwLock::new(init_engine_error));

    if let (Some(ref eng), Some(selected)) = (&engine, cfg.selected_model_path.clone()) {
        let eng_bg = Arc::clone(eng);
        let path_bg = selected.clone();
        let max_ctx = cfg
            .context_limit
            .clamp(ditch_core::MIN_CONTEXT_LIMIT, ditch_core::MAX_CONTEXT_LIMIT)
            as u32;
        let kv_quant = cfg.kv_quant.clone();
        let err_slot = Arc::clone(&last_engine_error);
        tokio::spawn(async move {
            let res = tokio::task::spawn_blocking(move || {
                eng_bg.load_model(&path_bg, max_ctx, &kv_quant)
            })
            .await;
            match res {
                Ok(Ok(())) => {
                    *err_slot.write().await = None;
                }
                Ok(Err(err)) => {
                    let msg = format!("failed to auto-load model '{selected}': {err:#}");
                    eprintln!("warning: {msg}");
                    *err_slot.write().await = Some(msg);
                }
                Err(err) => {
                    let msg = format!("model auto-load task failed: {err}");
                    eprintln!("warning: {msg}");
                    *err_slot.write().await = Some(msg);
                }
            }
        });
    }

    let auth_path = store
        .root()
        .parent()
        .unwrap_or(store.root())
        .join("devices.json");
    let mut auth = AuthStore::open(auth_path)?;
    if args.print_pair_code {
        let pair = auth.start_pairing(&args.listen, None);
        if !pair.qr_terminal.is_empty() {
            println!("{}", pair.qr_terminal);
        }
        println!(
            "PAIR_CODE={} URL={} EXPIRES_MS={}",
            pair.code, pair.suggested_url, pair.expires_at_unix_ms
        );
    }

    let (events, _) = broadcast::channel(256);
    let root_path = tools.root().to_path_buf();
    let initial_providers = state::default_providers(
        &cfg.api_base,
        &cfg.model,
        cfg.api_key.as_ref().map(|s| !s.is_empty()).unwrap_or(false),
    );
    let state = AppState {
        store,
        tools: Arc::new(RwLock::new(tools)),
        projects: Arc::new(RwLock::new(vec![root_path])),
        providers: Arc::new(RwLock::new(initial_providers)),
        config: Arc::new(RwLock::new(cfg)),
        config_path,
        config_warning: Arc::new(RwLock::new(config_warning)),
        engine: Arc::new(Mutex::new(engine)),
        engine_rebuild_mu: Arc::new(Mutex::new(())),
        last_engine_error,
        auth: Arc::new(Mutex::new(auth)),
        telemetry: Arc::new(Mutex::new(TelemetryCollector::new())),
        events,
        active_runs: Arc::new(Mutex::new(HashMap::new())),
        approvals: Arc::new(Mutex::new(HashMap::new())),
        listen_addr: args.listen.clone(),
        started_at: Instant::now(),
    };

    let static_dir = args.static_dir.or_else(|| {
        let candidate = PathBuf::from("apps/ditch-desktop/ui/dist");
        candidate.is_dir().then_some(candidate)
    });

    let app = routes::build_router(state.clone(), static_dir);
    let addr: SocketAddr = args.listen.parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("ditchd listening on http://{addr}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = tokio::signal::ctrl_c().await;
        let runs = state.active_runs.lock().await;
        for tok in runs.values() {
            tok.cancel();
        }
    })
    .await?;
    Ok(())
}
