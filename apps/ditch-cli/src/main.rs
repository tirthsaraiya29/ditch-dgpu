use anyhow::Result;
use clap::{Parser, Subcommand};
use ditch_core::SessionStore;
mod tui;

#[derive(Parser)]
#[command(name = "ditch", version, about = "Ditch dGPU local agent workspace")]
struct Args { #[command(subcommand)] command: Option<Command> }
#[derive(Subcommand)]
enum Command {
    /// Open the interactive terminal workspace.
    Tui,
    /// List locally persisted sessions.
    Sessions,
    /// Print runtime configuration diagnostics.
    Doctor,
}
fn main() -> Result<()> {
    let store = SessionStore::default_location()?;
    match Args::parse().command.unwrap_or(Command::Tui) {
        Command::Tui => tui::run(store),
        Command::Sessions => {
            for session in store.list()? { println!("{}  {}  ({} messages)", session.id, session.title, session.messages.len()); }
            Ok(())
        }
        Command::Doctor => {
            println!("Ditch dGPU runtime diagnostics");
            println!("Session store: {}", store.root().display());
            println!("Inference endpoint: {}", std::env::var("DITCH_API_BASE").unwrap_or_else(|_| "http://127.0.0.1:8080/v1".into()));
            println!("Model: {}", std::env::var("DITCH_MODEL").unwrap_or_else(|_| "local-model".into()));
            println!("A compatible local inference endpoint must be running before chat can generate responses.");
            Ok(())
        }
    }
}
