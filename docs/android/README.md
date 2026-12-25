# Ditch dGPU for Android

Status: **foundation scaffold — not a functional remote-control client yet**.

The Android app is a native Kotlin/Jetpack Compose application. It is a mobile client for the laptop-hosted Ditch dGPU system; it does not run the Ditch inference engine on the phone.

## Build

Requirements: JDK 17, Android SDK Platform 35 and Gradle 8.11.1.

From the repository root:

```sh
gradle :app:assembleDebug
gradle :app:testDebugUnitTest
```

The current scaffold intentionally has no host networking dependency. Chat, sessions, models and hardware screens communicate the absence of backend capabilities instead of presenting fake data or nonfunctional controls as working features.

## Package layout

- `com.ditchdgpu.mobile`: Android entry point.
- `ui`: app shell and navigation.
- `ui.theme`: fixed dark palette and Material 3 typography foundation.
- `ui.screens`: destination-level UI.
- `docs/android`: architecture, compatibility, API gaps and design decisions.

Networking, persistence, domain repositories and dependency injection are deferred until the host protocol exists. Introducing a speculative API now would create an incompatible client contract.
