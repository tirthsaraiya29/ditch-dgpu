# Ditch dGPU client protocol contract

**Status:** Implemented HTTP/SSE/WebSocket daemon API (`crates/ditch-server/src/routes.rs`) on default loopback listener `127.0.0.1:4190`, plus shared Rust domain envelope (`v1.0`). TLS/post-quantum transport and mDNS LAN discovery remain pending.

## Compatibility

The shared Rust domain currently defines protocol major version 1, minor version 0. A major mismatch is incompatible. A client must reject a peer minor version newer than the minor version it understands until compatibility rules are explicitly defined.

Every domain request envelope carries:
- protocol major and minor versions;
- a unique request identifier;
- a typed payload.

## Implemented daemon API (`ditchd`)

`crates/ditch-server/src/routes.rs` serves a REST + streaming API with bearer-token auth, OTP device pairing, and a CSRF guard middleware:

- **Health & pairing:** `GET /v1/health`, `POST /v1/pair/start`, `POST /v1/pair/complete`, `GET /v1/devices`, `DELETE /v1/devices/{id}`
- **Sessions:** `GET/POST /v1/sessions`, `GET/PATCH/DELETE /v1/sessions/{id}`, `POST /v1/sessions/{id}/messages`, `POST /v1/sessions/{id}/abort`, `POST /v1/sessions/{id}/clear`, `POST /v1/sessions/{id}/btw`, `GET /v1/sessions/{id}/diff`, `GET /v1/sessions/{id}/context`, `POST /v1/sessions/{id}/compact`
- **Models & providers:** `GET /v1/models`, `GET/POST /v1/models/dir`, `POST /v1/models/select`, `GET/POST /v1/providers`
- **Config, daemon & telemetry:** `GET/PATCH /v1/config`, `POST /v1/daemon/reload`, `GET /v1/telemetry`
- **Approvals:** `GET /v1/approvals`, `POST /v1/approvals/{id}/decide`
- **Workspace, files, git & terminal:** `GET /v1/files`, `GET /v1/files/content`, `GET /v1/git/status`, `GET /v1/git/diff`, `POST /v1/git/init`, `GET /v1/workspace/status`, `POST /v1/workspace/reload`, `POST /v1/project/init`, `GET/POST /v1/projects`, `POST /v1/projects/select`, `POST /v1/terminal/exec`
- **Streaming events:** `GET /v1/events` (SSE), `GET /v1/ws` (WebSocket)

The wire schema must evolve additively within a minor version. Removing or changing the meaning of an existing field requires a major version change. Unknown event variants must be handled as unsupported data rather than causing silent success.

## Security requirements before wider network deployment

1. Authenticate the host before accepting task or session data.
2. Authenticate and authorize each paired client.
3. Bind approvals to a specific task, tool, arguments digest and expiry.
4. Make cancellation and approval decisions idempotent.
5. Reject replayed or expired authorization material.
6. Never expose an unauthenticated LAN control endpoint.
7. Redact credentials and sensitive tool output from diagnostics.
8. Define explicit revocation and recovery semantics.
9. Publish cross-platform serialization and cryptographic interoperability vectors.
10. Have the cryptographic protocol independently reviewed before claiming post-quantum security.

## Remaining unimplemented items

TLS certificate lifecycle / termination, mDNS/LAN discovery, hybrid post-quantum key establishment (X25519 + ML-KEM-768 / ML-DSA), pagination, and monotonic replay cursors are not yet implemented.
