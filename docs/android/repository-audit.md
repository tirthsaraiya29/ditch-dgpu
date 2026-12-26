# Android companion repository audit (historical baseline)

> **Historical snapshot:** This audit predates the addition of the Rust workspace (`crates/`), C++20/C11 inference engine (`engine/`), daemon (`ditchd`), desktop web UI (`apps/ditch-desktop/ui`), and Android network/pairing implementation (`DitchApiClient.kt`, `HostStore.kt`). See `docs/android/implementation-plan.md` and `docs/android/feature-compatibility.md` for current status.

Audit scope: the complete recursive Git tree on the `app` branch, the Android Gradle project, Android source and manifest, existing Android documentation, repository README, GitHub Actions workflows, recent branch history, open pull requests/issues, and the latest available workflow runs.

## Findings

### What exists

- A single-module Kotlin Android application using Jetpack Compose and Material 3.
- A single Activity and five destinations: Chat, Sessions, Models, Hardware and Settings.
- A custom dark palette, bottom navigation, a searchable command palette and compact-screen scrolling.
- Explicit unavailable states for host-dependent capabilities. The UI does not fabricate model, hardware or session data.
- Initial architecture, design-system, compatibility and API-gap documentation.
- A GitHub Actions workflow for Android debug validation.

### What does not exist in this repository

The inspected tree contains no Rust source, agent runtime, inference engine, desktop host service, TUI, shared protocol schema, discovery advertisement, pairing implementation, network transport, cryptographic implementation, host identity store, session API, model API or telemetry collector.

The Android Gradle module has no networking, persistence, cryptographic or dependency-injection libraries and no unit or instrumentation test source sets. The manifest currently contains only the launcher activity. There is no host endpoint to connect to and no agreed wire contract.

The repository README explicitly describes the overall product as design and early development, with its system diagram representing target architecture rather than completed capabilities.

## Consequences for implementation

The existing mobile screens are an interface foundation, not a working remote-control client. Chat submission, model operations, hardware telemetry, sessions, discovery and pairing cannot be truthfully completed by adding Android-only UI or invented URLs.

The required next architectural input is the host-side implementation (or its source repository) and an accepted protocol contract covering host identity, discovery, authenticated pairing, session authorization, message/event framing, model operations, telemetry and revocation.

The requested X25519 + ML-KEM-768 hybrid key establishment and ML-DSA identity signatures must be designed as one cross-platform protocol. Android-only cryptographic code without a matching host implementation and interoperability vectors would not provide authenticated secure communication. No cryptographic implementation or post-quantum security claim is made by this branch.

## CI investigation

The previous Android workflow failed before Gradle because the runner initialized a SHA-1 Git repository while the GitHub remote advertised SHA-256 object IDs. The resulting error was `fatal: mismatched algorithms: client sha1; server sha256`.

The Android, CodeQL and Semgrep workflows now set Git's `init.defaultObjectFormat=sha256` for the job before checkout. The Android workflow fetches the event ref with a shallow checkout. This was verified by the runner completing checkout successfully after the change.

External GitHub Actions are pinned to full commit SHAs. The checkout, setup-java and Gradle action revisions were cross-checked against their official release refs; CodeQL v4 was resolved to its commit SHA. Semgrep CLI is version-pinned to 1.190.0.

## Current validation boundary

- Android validation runs Gradle configuration validation, debug APK assembly, JVM unit tests and Android lint.
- CodeQL analyzes the Kotlin/Java and GitHub Actions languages present in this repository.
- Semgrep applies broad code-security rules across tracked files and runs secret-specific rules against source and build configuration, avoiding known URL false positives in static website metadata.
- No release build, signing, deployment or publishing is performed by these workflows.
- No test result is considered successful until its corresponding GitHub Actions run completes successfully.

## Remaining blockers

1. The desktop/host source and inference runtime are absent from this repository.
2. The host protocol and identity/trust lifecycle have not been specified or implemented.
3. There is no matching cross-platform cryptographic implementation or independent review.
4. Real LAN/hotspot discovery, pairing, reconnection and revocation require a host listener and integration environment.
5. Android UI, lifecycle, networking and cryptographic test suites remain to be implemented after the domain contracts exist.
6. A physical Android device and a running host are required for final Wi-Fi/hotspot interoperability testing.

This audit intentionally distinguishes repository evidence from product aspirations. It should be updated as host-side code and protocol contracts are added.
