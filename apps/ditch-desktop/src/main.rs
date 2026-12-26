use anyhow::{Context, Result};
use clap::Parser;
use std::{
    path::PathBuf,
    process::{Child, Command, Stdio},
    time::Duration,
};

#[derive(Parser)]
#[command(
    name = "ditch-desktop",
    version,
    about = "Ditch dGPU desktop workspace launcher"
)]
struct Args {
    #[arg(long, default_value = "http://127.0.0.1:4190")]
    server: String,
    #[arg(long)]
    project: Option<PathBuf>,
    #[arg(long)]
    no_open: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    validate_server_url(&args.server)?;
    let mut daemon = ensure_daemon(&args.server, args.project).await?;
    if !args.no_open {
        open_app_window(&args.server)?;
    }
    println!("Ditch dGPU desktop available at {}", args.server);
    if let Some(mut child) = daemon.take() {
        let _ = child.wait();
    }
    Ok(())
}

fn validate_server_url(raw: &str) -> Result<()> {
    let parsed =
        reqwest::Url::parse(raw.trim()).with_context(|| format!("invalid server URL: {raw}"))?;
    let host = parsed.host_str().unwrap_or("");
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let is_loopback = bare.eq_ignore_ascii_case("localhost")
        || bare
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    match parsed.scheme() {
        "https" => Ok(()),
        "http" if is_loopback => Ok(()),
        "http" => {
            anyhow::bail!("refusing insecure http:// connection to non-loopback host; use https://")
        }
        scheme => anyhow::bail!("unsupported server URL scheme: {scheme}"),
    }
}

async fn ensure_daemon(base_url: &str, project: Option<PathBuf>) -> Result<Option<Child>> {
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(1))
        .build()?;
    let health = format!("{}/v1/health", base_url.trim_end_matches('/'));
    if http
        .get(&health)
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false)
    {
        return Ok(None);
    }

    let listen = base_url
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_end_matches('/');
    let exe = std::env::current_exe().ok();
    let bin_name = if cfg!(windows) {
        "ditchd.exe"
    } else {
        "ditchd"
    };
    let bin = exe
        .as_ref()
        .and_then(|p| p.parent().map(|d| d.join(bin_name)))
        .filter(|p| p.exists())
        .unwrap_or_else(|| PathBuf::from(bin_name));

    let mut cmd = Command::new(&bin);
    cmd.args(["--listen", listen]);
    if let Some(proj) = project {
        cmd.arg("--project").arg(proj);
    }
    let static_candidates = [
        PathBuf::from("apps/ditch-desktop/ui/dist"),
        exe.as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.join("../share/ditch-dgpu/ui"))
            .unwrap_or_default(),
    ];
    for c in static_candidates {
        if c.is_dir() {
            cmd.arg("--static-dir").arg(c);
            break;
        }
    }

    let child = cmd
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .with_context(|| format!("starting {}", bin.display()))?;

    for _ in 0..40 {
        if http
            .get(&health)
            .send()
            .await
            .map(|r| r.status().is_success())
            .unwrap_or(false)
        {
            return Ok(Some(child));
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Ok(Some(child))
}

fn open_app_window(url: &str) -> Result<()> {
    if cfg!(target_os = "macos") {
        let _ = Command::new("open")
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return Ok(());
    }
    if cfg!(target_os = "windows") {
        let _ = Command::new("cmd")
            .args(["/C", "start", "", url])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        return Ok(());
    }
    let app_arg = format!("--app={url}");
    for browser in [
        "brave-browser",
        "chromium",
        "chromium-browser",
        "google-chrome",
    ] {
        if Command::new(browser)
            .args([&app_arg, "--new-window"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .is_ok()
        {
            return Ok(());
        }
    }
    let _ = Command::new("xdg-open")
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    Ok(())
}
