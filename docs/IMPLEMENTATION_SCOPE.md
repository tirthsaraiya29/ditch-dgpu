# Ditch dGPU implementation scope

This document tracks the work authorized for the application branch. The custom inference engine and the host/runtime implementation are explicitly excluded from this workstream. Their interfaces may be specified, but no model execution engine or long-running host service is claimed or implemented here.

## Delivery rules

- Commit all implementation work directly to `app`, in small, reviewable commits.
- Never claim a capability is implemented because a screen, type, or interface exists.
- Every completed feature requires tests at the layer where its behavior can be verified.
- Keep desktop, TUI, and Android clients aligned to shared domain and protocol contracts.
- Preserve `main`; integration into it is a separate decision.
- Do not introduce fake telemetry, sample sessions, placeholder successful responses, or silent fallback behavior.
- Keep model inference and host/runtime work out of this branch scope unless separately authorized.

## Workstreams

| Workstream | Included | Excluded boundary |
|---|---|---|
| Shared domain contracts | Tasks, steps, approvals, events, protocol versioning | Runtime execution and transport server |
| Agent harness | Planning contracts, task lifecycle, context abstractions, verification contracts | Model-driven orchestration loop hosted by runtime |
| Tool ecosystem | Typed tool definitions, filesystem/Git/project tools, policy and audit interfaces | Daemon/process supervisor |
| Security | Threat model, identity and pairing specifications, protocol security requirements, client-side secure storage | Production cryptographic handshake without matching host implementation |
| Desktop | Complete workspace UI, project/session/task/approval views | Runtime service implementation |
| TUI | Complete keyboard-first task/session/tool/approval interface | Runtime service implementation |
| Android | Native companion screens, state handling, secure client storage, protocol client abstractions | Host listener and discovery responder |
| Quality | CI, unit/UI/integration tests, packaging and documentation | Inference benchmarks for an engine not in scope |

## Initial shared contracts

- `Task` and `TaskStatus` define durable task identity and validated state transitions.
- `TaskStep` defines acceptance work and dependency ordering.
- A task may only enter `completed` after every declared acceptance step has passed.
- `ApprovalRequest` records a one-time decision and its actor.
- `Envelope<T>` carries a protocol version and request identifier.
- `ClientRequest` and `HostEvent` define typed protocol vocabulary without claiming that a transport or host exists.

## Work remaining

### Agent and project domain
- [ ] Context/project/workspace models and indexing contracts.
- [ ] Agent plan representation and dependency validation.
- [ ] Tool catalog, schemas, capability declarations and audit records.
- [ ] Verification result model and evidence provenance.
- [ ] Checkpoint and recovery metadata contracts.

### Tooling and security
- [ ] Filesystem confinement hardened against symlink/reparse-point races.
- [ ] Shell and process policy contracts.
- [ ] Git operations and conflict reporting.
- [ ] Secret redaction and environment filtering.
- [ ] Threat model and security review.
- [ ] Cross-platform pairing and identity interoperability specification.

### User interfaces
- [ ] Desktop project explorer, task timeline, diff review, approvals and diagnostics.
- [ ] TUI task/session navigation, streaming-ready event display, approvals and diff inspection.
- [ ] Android host configuration, connection state, sessions, task details and approvals.
- [ ] Consistent loading, empty, error, disconnected and permission-denied states.
- [ ] Accessibility and keyboard/touch navigation.

### Quality and delivery
- [ ] Rust unit and property tests for domain contracts.
- [ ] Desktop UI and interaction tests.
- [ ] TUI event/state tests.
- [ ] Android ViewModel, Compose UI and lifecycle tests.
- [ ] Cross-client protocol serialization fixtures.
- [ ] Linux, macOS and Windows build matrix.
- [ ] Android device/emulator validation.
- [ ] Installer and upgrade validation.

## Status vocabulary

- **Implemented:** behavior exists in source and has direct tests.
- **Partial:** a real subset exists; limitations are explicit.
- **Specified:** contract/documentation exists, but behavior is not implemented.
- **Blocked:** requires the excluded host/runtime or inference engine.
- **Not started:** no implementation or specification exists.
