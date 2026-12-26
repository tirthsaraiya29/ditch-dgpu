# Android architecture

## Product boundary

The Android application is a remote control and observability client for a Ditch dGPU installation running on a supported computer. Model execution remains on the host. The Android process must never imply that inference is running on the phone.

The daemon (`ditchd` in `crates/ditch-server`) implements the `/v1/*` HTTP/SSE/WebSocket API with OTP pairing and bearer-token authentication. TLS/post-quantum transport and mDNS LAN discovery remain pending.

## Current implementation

The app uses Kotlin, Jetpack Compose, Material 3 with selectable Dark, Light, and System themes, Navigation Compose with drawer navigation, a single Activity, and destination-level composables.

`DitchApiClient.kt` implements HTTP/WebSocket communication against `ditchd` (`/v1/*`) with `X-Ditch-Client: android`, response validation, and exponential-backoff WebSocket reconnects. `HostStore.kt` stores host URL and bearer token encrypted with Android Keystore AES-GCM (with legacy plaintext migration). Diagnostics logging is provided by `DiagnosticsLog.kt`.

## Target architecture after protocol definition

```text
Compose UI
   |
ViewModels + immutable UI state (StateFlow)
   |
Use cases / domain models
   |
Repository interfaces
   |
Host API client ---- Secure credential store (Android Keystore)
   |
Versioned host service + authenticated event stream
   |
Rust agent runtime <-> native inference engine
```

Adopt MVVM, repository interfaces, structured concurrency and lifecycle-aware collection as those layers become implementable. Introduce dependency injection when there are enough concrete implementations to justify it.

## Proposed module boundaries

- `core/designsystem`: tokens, typography and shared technical components.
- `core/networking`: authenticated HTTP and streaming transport.
- `core/security`: pairing, trust verification, credential encryption and revocation.
- `core/storage`: DataStore and Room persistence.
- `feature/connection`: discovery, manual host entry and pairing.
- `feature/chat`: sessions, streaming and cancellation.
- `feature/sessions`: history and lifecycle actions.
- `feature/models`: inventory and load/unload/select actions.
- `feature/hardware`: host and inference telemetry.
- `feature/tools`: execution events and approval gates.
- `feature/settings`: client and host preferences.

These are target boundaries, not existing modules. Avoid creating empty Gradle modules until their contracts and dependencies are known.

## Security invariants

1. A host is connected only after authenticated protocol verification.
2. TLS validation errors are fatal; no insecure downgrade or trust-all certificate path.
3. Pairing binds a user-approved host identity to a revocable client credential.
4. Secrets are never stored in plaintext, logs, analytics or saved UI state.
5. Tool approval decisions are made by deterministic host policy, never inferred from model text.
6. The client shows actual permission scope and host identity before approval.
7. Network changes, process death and reconnects must not duplicate user messages or tool actions.
8. Host telemetry includes source timestamps and explicit unavailable states.

## Open architectural decisions

- Host service bind address and exposure policy.
- API version negotiation and minimum supported host version.
- Pairing protocol, key agreement, host identity and credential revocation.
- HTTP request/response schemas and error envelope.
- Streaming transport (WebSocket or SSE), event IDs, replay and resume semantics.
- Session ownership and conflict handling across multiple clients.
- Tool permission model and approval expiry.
- Telemetry schema, sampling cadence and stale-data semantics.
- Local data retention, backup exclusions and account/device reset behavior.
