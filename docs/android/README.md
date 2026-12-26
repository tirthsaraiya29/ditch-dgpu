# Ditch dGPU for Android

Status: **implemented companion client (pending Android SDK build/device validation)**.

The Android app is a native Kotlin/Jetpack Compose application. It is a mobile client for the laptop-hosted Ditch dGPU daemon (`ditchd`); it does not run the Ditch inference engine on the phone.

## Build

Requirements: JDK 17+, Android SDK Platform 37.2 (`targetSdk 35`), and Gradle 9.9.4 (bootstrap configured in `build.sh`/`build.bat`).

From the repository root:

```sh
gradle :app:assembleDebug
gradle :app:testDebugUnitTest
gradle :app:lintDebug
```

## Implemented capabilities

- OTP pairing and bearer token authentication persisted with Android Keystore AES-GCM encryption (`HostStore.kt`).
- HTTP client (`DitchApiClient.kt`) with `X-Ditch-Client: android`, status checks, project/file listing, attachments, config updates, and exponential-backoff WebSocket reconnection (`1s..30s`).
- Session streaming with tool-call, reasoning (`showThinking`), and error part rendering (`HomeScreen.kt`).
- Workspace file attachment picker, on-device `SpeechRecognizer` dictation, sound cues (`ToneGenerator`), and notifications (`NotificationCompat`).
- Diagnostics ring buffer and zip exporter via `FileProvider` (`DiagnosticsLog.kt`), plus `App Log`, `Network`, `Session Lab`, `Server Details`, and optional Choreographer FPS/heap overlay (`DitchApp.kt`).

## Package layout

- `com.ditchdgpu.mobile`: Android entry point and Compose shell.
- `com.ditchdgpu.mobile.data`: API client, Keystore-backed host store, models, and diagnostics logger.
- `com.ditchdgpu.mobile.ui.theme`: monochrome charcoal Material 3 theme.
- `com.ditchdgpu.mobile.ui.screens`: chat, drawer, settings, appearance, and developer/diagnostics screens.
- `docs/android`: architecture, compatibility, API gaps, and design decisions.
