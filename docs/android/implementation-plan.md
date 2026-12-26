# Android implementation plan

## Phase 1 - repository research and architecture
**Status: complete.**
- Established feature compatibility matrix, API gap report, architecture, and monochrome design-system tokens.

## Phase 2 - application foundation
**Status: implemented.**
- Native Kotlin/Compose Gradle project (`compileSdk 37.2`, `targetSdk 35`, `com.ditchdgpu.mobile`).
- Monochrome charcoal palette (`Color.kt`) aligned with `DESIGN.md` and WCAG AA contrast.
- Session drawer with grouping (`None`/`Project`/`Date`), pinned open sessions, and settings screens.
- Still required: automated UI tests, adaptive-layout audit, and device screenshots.

## Phase 3 - host connectivity
**Status: implemented (pending device validation).**
- OTP pairing and bearer token auth against `ditchd` with Android Keystore AES-GCM encryption and legacy plaintext migration (`HostStore.kt`).
- `network_security_config.xml` restricts cleartext traffic to `localhost`, `127.0.0.1`, and `10.0.2.2` (**known blocker `AND-018`:** LAN IP cleartext pairing is currently blocked until TLS or explicit LAN policy is configured).
- `X-Ditch-Client: android` header, `isSuccessful` response checks, and exponential-backoff (`1s..30s`) WebSocket reconnect loop (`DitchApiClient.kt`).

## Phase 4 - chat and sessions
**Status: implemented (pending device validation).**
- Real session loading, message streaming, structured `msg.parts` rendering (reasoning, tool calls, errors), `Return` key send toggle, and workspace file attachment picker.
- On-device `SpeechRecognizer` dictation, sound cues, and notifications.

## Phase 5 - models and hardware
**Status: implemented (pending device validation).**
- Live model list, filter/toggle/hide-unused controls, and explicit `selectModel` error reporting.
- Real engine telemetry fields from `ditchd` (note: `Models.kt` still keeps the legacy `SampleData` object name containing a hardcoded `changelog`, pending cleanup in Android source).

## Phase 6 - diagnostics, developer tools, and security
**Status: implemented (pending device validation).**
- Thread-safe app/network diagnostics ring buffer (`DiagnosticsLog.kt`) with `FileProvider` zip export.
- In-app viewers for `App Log`, `Network`, `Session Lab`, and `Server Details`, plus Choreographer FPS/heap overlay and a debug layout-bounds toggle (global outline/overlay toggle; per-node bounds highlighting tracked under `AND-011`).
- Host-side permission policy synced via `/v1/config` (`autoAcceptPermissions`).

## Phase 7 - hardening
**In progress.**
- Pending Android SDK build (`:app:assembleDebug`), unit tests (`:app:testDebugUnitTest`), lint (`:app:lintDebug`), accessibility review, and release signing.
