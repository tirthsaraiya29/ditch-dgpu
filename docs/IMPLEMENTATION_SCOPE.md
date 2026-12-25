# Ditch dGPU implementation scope

This document tracks the work across the application workspace and the standalone C++20/C11 inference engine (`engine/`).

## Delivery rules

- Never claim a capability is implemented or validated because a screen, type, interface, or design doc exists.
- Every completed feature requires tests at the layer where its behavior can be verified.
- Keep desktop, TUI, and Android clients aligned to shared domain and protocol contracts.
- Preserve `main`; integration into it is a separate decision.
- Do not introduce fake telemetry, sample sessions, placeholder successful responses, or silent fallback behavior.
- Do not claim model compatibility until real checkpoints are loaded and verified on disk.

## Workstreams

| Workstream | Included | Excluded boundary |
|---|---|---|
| Shared domain contracts | Tasks, steps, approvals, events, protocol versioning | N/A |
| Agent harness | Planning contracts, task lifecycle, context abstractions, verification contracts | Remote cloud dependencies required for local operation |
| Standalone inference engine (`engine/`) | C++20/C11 non-NVIDIA engine targeting CPU SIMD, Vulkan iGPU, Apple Silicon / MLX (unvalidated on Linux), capability-gated NPU, SSD streaming, and Dory 2.0 4B (loops 1..4) | CUDA, cuBLAS, TensorRT, and discrete NVIDIA stacks |
| Upstream engine audit | Option A external reference audit against `https://github.com/ggml-org/llama.cpp` ([UPSTREAM_AUDIT.md](engine/UPSTREAM_AUDIT.md)) | Unaudited vendoring or unpinned branch tracking |
| Tool ecosystem | Typed tool definitions, filesystem/Git/project tools, policy and audit interfaces | Unbounded arbitrary execution without policy checks |
| Security | Threat model, engine parsing/overflow checks, loopback-only binding, session isolation, identity/pairing specs | Unverified cryptographic or post-quantum claims |
| Desktop | Workspace UI, project/session/task/approval views | Fake runtime telemetry |
| TUI | Keyboard-first task/session/tool/approval interface | Fake runtime telemetry |
| Android | Native companion screens, state handling, secure client storage, OTP pairing client | Unauthenticated remote exposure |
| Quality | CI (Rust, Android, Engine, Sanitizers, CodeQL, brand and no-CUDA checks), docs | Unmeasured benchmark claims |

## Engine scope and validation status

See [docs/engine/MODEL_SUPPORT_MATRIX.md](engine/MODEL_SUPPORT_MATRIX.md) for the honest per-architecture matrix:

- **Dense decoder:** target architecture; pending checkpoint validation (no weights on disk).
- **MoE:** target architecture with memory-budgeted expert residency and SSD streaming; pending checkpoint validation.
- **Dory 2.0 4B (loops 1..4):** non-NVIDIA compatibility target; pending checkpoint validation.
- **Apple Silicon / MLX:** target unified-memory backend; unvalidated on Linux hosts.
- **NPU:** capability-gated only; never assumed present.
- **Build scripts (`build.sh` / `build.bat`):** device-aware default-on integration plan documented in [../BUILDING.md](../BUILDING.md).

## Initial shared contracts

- `Task` and `TaskStatus` define durable task identity and validated state transitions.
- `TaskStep` defines acceptance work and dependency ordering.
- A task may only enter `completed` after every declared acceptance step has passed.
- `ApprovalRequest` records a one-time decision and its actor.
- `Envelope<T>` carries a protocol version and request identifier.
- `ClientRequest` and `HostEvent` define typed protocol vocabulary.

## Work remaining

### Inference engine (`engine/`)
- [ ] Pin and audit an upstream `llama.cpp` revision when network access is available; record SHA in [PATCH_LEDGER.md](engine/PATCH_LEDGER.md).
- [ ] Validate Dense decoder, MoE, and Dory 2.0 4B (loops 1..4) against real checkpoints on disk.
- [ ] Validate Vulkan iGPU backend on representative integrated-graphics laptops.
- [ ] Validate Apple Silicon / MLX backend on macOS Apple Silicon hardware.
- [ ] Validate capability-gated NPU path on hardware with public driver support.
- [ ] Measure SSD streaming throughput and latency under real memory pressure.
- [ ] Expand fuzzing corpus for untrusted model headers, tensor descriptors, and tokenizers.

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
- [ ] Engine CTest and ASan/UBSan/LSan zero-leak verification in CI.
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
- **Pending checkpoint validation:** engine architecture or target exists without verified model weights on disk.
- **Not started:** no implementation or specification exists.
