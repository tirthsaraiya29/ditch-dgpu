mod client;
mod tui;

use anyhow::Result;
use clap::{Parser, Subcommand};
use client::{ensure_daemon, DaemonClient};
use ditch_core::SessionStore;

#[derive(Parser)]
#[command(name = "ditch", version, about = "Ditch dGPU local agent workspace")]
struct Args {
    #[arg(long, default_value = "http://127.0.0.1:4190", global = true)]
    server: String,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Open the interactive terminal workspace.
    Tui,
    /// List locally persisted sessions.
    Sessions,
    /// List models from the configured inference endpoint.
    Models,
    /// Generate a short-lived pairing code for the Android companion.
    Pair,
    /// Print runtime configuration diagnostics.
    Doctor,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let store = SessionStore::default_location()?;

    match args.command.unwrap_or(Command::Tui) {
        Command::Tui => {
            let mut spawned = ensure_daemon(&args.server).await.ok().flatten();
            let client = DaemonClient::new(&args.server)?;
            let res = tui::run(client).await;
            if let Some(mut child) = spawned.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            res
        }
        Command::Sessions => {
            for session in store.list()? {
                println!("{}  {}  ({} messages)", session.id, session.title, session.messages.len());
            }
            Ok(())
        }
        Command::Models => {
            let client = DaemonClient::new(&args.server)?;
            let payload = client.list_models().await?;
            println!("Endpoint: {}", payload.endpoint);
            println!("Active model: {}", payload.active_model);
            if let Some(err) = payload.error {
                println!("Error: {err}");
            } else {
                for m in payload.models {
                    println!("  {}", m.id);
                }
            }
            Ok(())
        }
        Command::Pair => {
            let client = DaemonClient::new(&args.server)?;
            let pair = client.pair_start().await?;
            if !pair.qr_terminal.is_empty() {
                println!("{}", pair.qr_terminal);
                println!();
            }
            println!("Scan with your phone camera (opens Ditch dGPU and connects automatically).");
            println!("Host:         {} ({})", pair.host_name, pair.suggested_url);
            println!("Pairing code: {}  (expires in 5 min)", pair.code);
            println!("Direct link:  {}", pair.qr_payload);
            Ok(())
        }
        Command::Doctor => {
            println!("Ditch dGPU runtime diagnostics");
            println!("Session store:      {}", store.root().display());
            println!("Daemon URL:         {}", args.server);
            println!(
                "Inference endpoint: {}",
                std::env::var("DITCH_API_BASE").unwrap_or_else(|_| "http://127.0.0.1:8080/v1".into())
            );
            println!(
                "Model:              {}",
                std::env::var("DITCH_MODEL").unwrap_or_else(|_| "local-model".into())
            );
            if let Ok(client) = DaemonClient::new(&args.server) {
                match client.health().await {
                    Ok(h) => println!("Daemon status:      ok (v{}, protocol {}.{})", h.version, h.protocol_major, h.protocol_minor),
                    Err(_) => println!("Daemon status:      not running (ditch tui auto-starts loopback ditchd)"),
                }
            }
            Ok(())
        }
    }
}
