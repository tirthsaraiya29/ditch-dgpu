# Desktop and TUI architecture

## Platform strategy

The desktop app, daemon, and terminal client are Rust binaries sharing `ditch-core` and `ditch-server`:

- **`ditchd`:** Local HTTP/SSE/WebSocket daemon listening on `127.0.0.1:4190` by default (configurable via `--listen`). Serves both the `/v1/*` API and static desktop web UI assets (`--static-dir`).
- **Desktop web UI (`apps/ditch-desktop/ui`):** Vite + TypeScript web interface served by `ditchd`, bundled via `bun` (or `npm install --no-audit --no-fund`).
- **`ditch-desktop`:** Desktop launcher/host shell connecting to `ditchd`.
- **TUI (`ditch tui`):** Ratatui and Crossterm terminal workspace.
- **Inference engine (`engine/`):** Built-in C++20/C11 CPU inference engine linked via the native FFI adapter.

All components target Linux, macOS, and Windows.

## Shared core

- Session, message, approval, model catalog, and telemetry types are shared in `ditch-core`.
- Sessions are persisted as JSON in the platform's per-user application data directory.
- Default daemon endpoint: `http://127.0.0.1:4190`.
- Model discovery scans GGUF headers without loading full weights into RAM.

## Current capability boundary

The repository implements `ditchd`, the native C++20/C11 CPU inference engine (synthetic unit-tested), the terminal workspace, the Vite/TS desktop web UI, and the Android companion with OTP pairing. Real GGUF checkpoint validation, Vulkan compute dispatch, TLS/post-quantum transport, and LAN discovery remain pending.

## Build

Install a current stable Rust toolchain, CMake 3.20+ with a C++20/C11 compiler, and `bun` (or `npm`).

```sh
cargo run -p ditch -- tui
cargo run -p ditch -- sessions
cargo run -p ditch -- doctor
cargo run -p ditchd -- --listen 127.0.0.1:4190 --static-dir apps/ditch-desktop/ui/dist
cargo run -p ditch-desktop
cargo test --workspace
```

For full end-to-end builds including the C++ engine, desktop UI, and Android APK, use `./build.sh` or `build.bat` (see `BUILDING.md`).
