# Android implementation plan

## Phase 1 — repository research and architecture
**Status: complete for the current repository snapshot.**
- Inspected the full recursive `main` Git tree, README, website notes and current-status checklist.
- Confirmed there is no host runtime/API implementation or Android project in the inspected tree.
- Created the feature compatibility matrix, API gap report, architecture, design-system and OpenCode-reference documents.

## Phase 2 — application foundation
**Status: partially implemented on `app`.**
- Native Kotlin/Compose Gradle project and Android entry point.
- Fixed dark palette and five-destination navigation shell.
- Searchable command palette for implemented destinations, including Ctrl+K for external keyboards.
- Explicit unavailable states for host-dependent destinations.
- Android CI workflow.
- Still required: real build verification, adaptive layouts, accessibility pass, automated UI tests and device screenshots.

## Phase 3 — host connectivity
**Blocked by backend contract.**
- Define host service exposure, discovery and authenticated pairing before implementing network calls.
- Add Android Keystore-backed credentials only after credential format and rotation rules are agreed.
- Add reconnection and network-change handling after transport semantics exist.

## Phase 4 — chat and sessions
**Blocked by agent runtime and API.**
- Requires stable session/message IDs, streaming event schema, replay/resume semantics and cancellation contract.
- Then implement ViewModels, repositories, incremental rendering and duplicate suppression.

## Phase 5 — models and hardware
**Blocked by inference/model/telemetry APIs.**
- Requires real model catalog and load-state operations.
- Requires host telemetry schema with capability and availability metadata.

## Phase 6 — tools, approvals and security
**Blocked by host permission implementation.**
- Approval policy must be deterministic and enforced on the host.
- Client displays scoped requests and binds decisions to unique request IDs.

## Phase 7 — hardening
**Not started.**
- Unit, integration and UI tests.
- Device-size, keyboard, lifecycle and accessibility validation.
- Network failure and reconnect testing.
- Release signing and reproducible release pipeline.
