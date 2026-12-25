# Desktop and TUI foundation

## Platform strategy

The desktop application and terminal client are native Rust programs sharing the `ditch-core` crate. The desktop UI uses eframe/egui native windows; the terminal UI uses Ratatui and Crossterm. Neither is a WebView wrapper. Both target Linux, macOS and Windows.

## Shared core

- Session and message domain types are shared.
- Sessions are persisted as JSON in the platform's per-user application data directory.
- Both frontends use the same inference adapter and configuration.
- Default inference endpoint: `http://127.0.0.1:8080/v1`.
- Optional environment configuration: `DITCH_API_BASE`, `DITCH_MODEL`, and `DITCH_API_KEY`.

## Current capability boundary

The desktop and TUI currently provide local session creation, listing, persistence, conversation history and request/response integration with an explicitly configured OpenAI-compatible inference endpoint. The application does not yet contain its custom transformer inference engine, agent planner, permissioned tool executor, desktop host service, LAN discovery, pairing or hybrid post-quantum transport. These are subsequent implementation milestones; the endpoint adapter is an integration seam, not a claim that the native engine exists.

## Build

Install a current stable Rust toolchain and the platform's native window-system build prerequisites.

```sh
cargo run -p ditch -- tui
cargo run -p ditch -- sessions
cargo run -p ditch -- doctor
cargo run -p ditch-desktop
cargo test --workspace
```

Linux may require GTK/Wayland/X11 development packages according to the selected distribution. macOS requires Xcode command-line tools. Windows requires Visual Studio C++ Build Tools. CI compiles and tests the workspace on all three operating systems.
