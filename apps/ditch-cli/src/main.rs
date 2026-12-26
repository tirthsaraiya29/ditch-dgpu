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
    #[arg(long, global = true)]
    models_dir: Option<std::path::PathBuf>,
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
    Pair {
        /// Expose ditchd over a persistent encrypted opentunnel.xyz URL.
        #[arg(long)]
        remote: bool,
    },
    /// Print runtime configuration diagnostics.
    Doctor,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let store = SessionStore::default_location()?;

    match args.command.unwrap_or(Command::Tui) {
        Command::Tui => {
            let (mut spawned, daemon_err) =
                match ensure_daemon(&args.server, args.models_dir.as_deref()).await {
                    Ok(child) => (child, None),
                    Err(err) => {
                        eprintln!("Error starting daemon: {err}");
                        (None, Some(err.to_string()))
                    }
                };
            let client = DaemonClient::new(&args.server)?;
            let res = tui::run(client, daemon_err).await;
            if let Some(mut child) = spawned.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
            res
        }
        Command::Sessions => {
            for session in store.list()? {
                println!(
                    "{}  {}  ({} messages)",
                    session.id,
                    session.title,
                    session.messages.len()
                );
            }
            Ok(())
        }
        Command::Models => {
            let client = DaemonClient::new(&args.server)?;
            if let Some(ref dir) = args.models_dir {
                client.set_models_dir(dir).await?;
            }
            let payload = client.list_models().await?;
            println!("Endpoint: {}", payload.endpoint);
            println!("Active model: {}", payload.active_model);
            if let Some(err) = payload.error {
                println!("Error: {err}");
            } else {
                for m in payload.models {
                    let meta = m.meta_summary();
                    if meta.is_empty() {
                        println!("  {}", m.display_name());
                    } else {
                        println!("  {}  ({})", m.display_name(), meta);
                    }
                }
            }
            Ok(())
        }
        Command::Pair { remote } => {
            let client = DaemonClient::new(&args.server)?;
            let public_url = if remote {
                eprintln!("Notice: --remote exposes this daemon via the third-party opentunnel.xyz relay.");
                let port = extract_port(&args.server);
                Some(ensure_opentunnel(port)?)
            } else {
                None
            };
            let pair = client.pair_start_with_url(public_url.as_deref()).await?;
            if !pair.qr_terminal.is_empty() {
                println!("{}", pair.qr_terminal);
                println!();
            }
            println!("Scan with your phone camera (opens Ditch dGPU and connects automatically).");
            println!("Host:         {} ({})", pair.host_name, pair.suggested_url);
            if remote {
                println!("Tunnel:       persistent blind-TLS via opentunnel.xyz");
            }
            println!("Pairing code: {}  (expires in 5 min)", pair.code);
            println!("Direct link:  {}", pair.qr_payload);
            Ok(())
        }
        Command::Doctor => {
            println!("Ditch dGPU runtime diagnostics");
            println!("Session store:      {}", store.root().display());
            println!("Daemon URL:         {}", args.server);
            println!("Inference endpoint: {}", ditch_core::BUILTIN_ENGINE_URI);
            match ditch_core::NativeEngine::probe_capabilities() {
                Ok(caps) => {
                    println!("Engine ABI:         {}", caps.abi_version);
                    println!("Logical cores:      {}", caps.logical_cores);
                    println!("Vulkan available:   {}", caps.has_vulkan);
                    println!("AVX2 / NEON:        {} / {}", caps.has_avx2, caps.has_neon);
                    println!("MLX / NPU:          {} / {}", caps.has_mlx, caps.has_npu);
                }
                Err(e) => println!("Engine probe error: {e}"),
            }
            if let Some(ref models_dir) = args.models_dir {
                println!("Models dir:         {}", models_dir.display());
            }
            println!(
                "Model:              {}",
                std::env::var("DITCH_MODEL").unwrap_or_else(|_| "ditch-local".into())
            );
            if let Ok(client) = DaemonClient::new(&args.server) {
                match client.health().await {
                    Ok(h) => {
                        println!(
                            "Daemon status:      ok (v{}, protocol {}.{})",
                            h.version, h.protocol_major, h.protocol_minor
                        );
                        if let Ok(cfg) = client.config().await {
                            println!("Active model:       {}", cfg.model);
                            println!("Default mode:       {:?}", cfg.default_mode);
                        }
                    }
                    Err(_) => println!(
                        "Daemon status:      not running (ditch tui auto-starts loopback ditchd)"
                    ),
                }
            }
            Ok(())
        }
    }
}

fn extract_port(server_url: &str) -> u16 {
    let without_scheme = server_url
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    let host_port = without_scheme.split('/').next().unwrap_or(without_scheme);
    host_port
        .rsplit(':')
        .next()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(4190)
}

fn find_opentunnel_bin() -> Option<std::path::PathBuf> {
    if let Ok(status) = std::process::Command::new("opentunnel")
        .arg("--version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
    {
        if status.success() {
            return Some(std::path::PathBuf::from("opentunnel"));
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        for rel in [
            ".local/bin/opentunnel",
            ".opentunnel/bin/opentunnel",
            ".cargo/bin/opentunnel",
        ] {
            let p = std::path::PathBuf::from(&home).join(rel);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

fn ensure_opentunnel(port: u16) -> Result<String> {
    let bin = find_opentunnel_bin().ok_or_else(|| {
        anyhow::anyhow!(
            "opentunnel CLI not found. Install it once with:\n  curl -fsSL https://opentunnel.xyz/install | sh\nThen re-run: ditch pair --remote"
        )
    })?;

    // Reuse an existing persistent route for this port if present.
    let port_str = port.to_string();
    if let Ok(out) = std::process::Command::new(&bin)
        .args(["route", "list"])
        .output()
    {
        let combined = format!(
            "{}\n{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        for line in combined.lines() {
            if line.contains(&port_str) {
                if let Some(url) = extract_opentunnel_url(line) {
                    return Ok(url);
                }
            }
        }
    }

    // Create a persistent blind-TLS route for the daemon port.
    let out = std::process::Command::new(&bin)
        .args(["route", "add", &port_str])
        .output()?;
    let combined = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    if let Some(url) = extract_opentunnel_url(&combined) {
        return Ok(url);
    }
    Err(anyhow::anyhow!(
        "Could not obtain an opentunnel.xyz URL for port {port_str}.\nOutput:\n{}",
        combined.trim()
    ))
}

fn extract_opentunnel_url(text: &str) -> Option<String> {
    text.split_whitespace()
        .map(|tok| tok.trim_matches(|c: char| ",;()[]{}'\"<>".contains(c)))
        .find(|tok| {
            (tok.starts_with("https://") || tok.starts_with("http://"))
                && tok.contains("opentunnel.xyz")
        })
        .map(|u| u.trim_end_matches('/').to_owned())
}
