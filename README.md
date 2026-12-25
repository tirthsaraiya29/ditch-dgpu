# ditch-dgpu

**A local-first autonomous engineering environment with its own custom inference engine, designed specifically for thin laptops.**

ditch-dgpu is intended to bring model execution, agent orchestration, software development, and visual computer interaction into one cohesive system. It is not designed to be a general-purpose GPU workstation stack. Its focus is making capable local agents practical on portable machines that rely on integrated graphics or the CPU.

The project combines two tightly integrated foundations:

- **An autonomous agent harness** that plans work, manages context, operates tools, edits projects, validates results, and coordinates long-running tasks.
- **A purpose-built inference engine** developed and tuned for the supported thin-laptop hardware classes, rather than depending on a separately installed inference server.

The goal is a complete environment with terminal, desktop, and mobile interaction surfaces, backed by one consistent agent runtime and a custom local model execution stack.

> [!WARNING]
> **DESIGN AND EARLY DEVELOPMENT**
>
> This repository is currently an architectural and implementation project. The architecture, interfaces, and roadmap below describe the intended system; they are not a claim that every listed capability is already implemented, stable, or supported. Hardware support, model compatibility, visual interaction, and performance must be verified through working builds and reproducible tests before being described as complete.

## Design goals

1. **Thin-laptop-first:** optimize for portable systems without discrete graphics. Avoid assumptions about desktop-class cooling, power budgets, memory capacity, or dedicated VRAM.
2. **One integrated system:** the agent harness and inference engine are developed together, with a defined internal interface and shared resource accounting.
3. **Local-first operation:** run models on the device whenever practical. Remote model providers may be optional adapters, but they must not be required for the core local workflow.
4. **Multiple interaction surfaces:** provide a terminal interface, a full desktop interface, and a mobile companion experience without creating separate agent implementations.
5. **Visual and tool-based agency:** support structured tools as well as visual interaction with browser and desktop interfaces, with explicit verification of actions and outcomes.
6. **Controlled autonomy:** the model proposes; the harness owns permissions, execution, state, retries, validation, and completion decisions.
7. **Measured engineering:** correctness, resource use, compatibility, and performance are demonstrated through repeatable benchmarks and tests.

## Hardware scope

The project deliberately targets a narrow class of portable hardware.

| Hardware class | Intended execution path |
|---|---|
| Thin laptops with integrated GPUs exposing Vulkan | Vulkan-based GPU acceleration, with CPU fallback |
| Apple Silicon laptops | Unified-memory target via Metal / MLX (macOS only; unvalidated on Linux hosts) |
| Snapdragon-based laptops | ARM64 and Qualcomm-platform-aware execution, with capability-gated NPU probing |
| CPU-only thin laptops | Optimized CPU inference with runtime feature detection and power-aware scheduling |

**Discrete GPUs are outside the intended product scope.** The project is not trying to scale up to large workstation GPUs. It is intended to make the best practical use of the hardware already inside a thin laptop.

### Hardware principles

- Detect CPU architecture, instruction-set support, core topology, memory capacity, and available graphics/compute capabilities at runtime.
- Treat integrated graphics as a shared-memory resource, not as a discrete card with a large independent VRAM pool.
- Keep a fully functional CPU path for machines without a usable GPU backend.
- Use ARM64-specific optimizations where available on Snapdragon systems.
- Avoid assuming that a Snapdragon NPU, GPU feature, driver extension, or vendor SDK is present; probe capabilities and select only validated paths.
- Respect thermal limits, battery state, memory pressure, and sustained power constraints.
- Keep GPU initialization optional so a driver or graphics failure does not prevent CPU inference.

## System architecture

The product is organized into four major layers:

```text
                         ditch-dgpu
                              |
          +-------------------+-------------------+
          |                   |                   |
          v                   v                   v
     Agent Runtime       Inference Engine    Interaction Surfaces
       Rust core           Native core        TUI / Desktop / Mobile
          |                   |                   |
   +------+-------+     +-----+------+      +-----+------+
   |              |     |            |      |            |
   v              v     v            v      v            v
 Planner       Context  CPU       Vulkan   Terminal    GUI / Mobile
 Scheduler     Memory   Backend   Backend  Interface   Clients
   |              |     |            |
   +------+-------+     +-----+------+
          |                   |
          v                   v
   Tool / Project Layer <-> Model Runtime
          |
   +------+------+----------------+
   |             |                |
   v             v                v
 Browser      Desktop          Files / Shell /
 Interaction  Interaction      Git / Project Tools
   |             |                |
   +-------------+----------------+
                 |
                 v
       Independent Verification
      Tests / Visual Assertions /
       State Checks / Audit Trail
```

This is the target architecture. Interfaces and components will be refined as implementation progresses.

## 1. Agent harness

The agent harness is the control plane of the system. It is responsible for turning a user request into a traceable workflow, coordinating model calls and tools, and determining whether the requested result has actually been achieved.

### Engineering workflow

The intended development loop is:

1. **Understand:** inspect the request, repository, environment, and constraints.
2. **Plan:** produce an actionable architecture and implementation plan.
3. **Decompose:** split the work into small, reviewable tasks with dependencies and completion criteria.
4. **Implement:** apply changes through scoped tools and controlled file operations.
5. **Test:** create and run relevant unit, integration, and end-to-end tests.
6. **Review:** inspect diffs, interfaces, regressions, security implications, and test coverage independently.
7. **Repair:** diagnose failures and perform bounded correction attempts.
8. **Verify:** confirm behavior through executable tests, state checks, and visual assertions where relevant.
9. **Checkpoint:** preserve progress and create traceable commits at validated milestones.
10. **Report:** summarize what changed, what passed, what failed, and what remains incomplete.

The harness must distinguish between a model claiming that an action succeeded and evidence that the action succeeded.

### Model routing and orchestration

The harness should support multiple model configurations and roles without coupling workflow logic to one model family.

Planned capabilities:

- Model/provider adapters behind a stable request interface.
- Per-task model selection and configurable routing.
- Separate planning, implementation, review, and verification roles.
- Context assembly based on the current task and project state.
- Request budgets, cancellation, deadlines, and retry limits.
- Structured tool-call validation and response normalization.
- Streaming output and resumable long-running tasks.
- Persistent task state, checkpoints, and recovery after interruption.
- Local model selection based on available memory, compute capability, and latency.

The built-in inference engine is intended to be the primary local execution path. External providers may be integrated as optional adapters, but the harness must retain the same permission and validation boundaries regardless of provider.

### Tool execution and permissions

Model output is untrusted input. A generated tool call must never become executable merely because a model requested it.

The harness should enforce:

- Explicit tool schemas and argument validation.
- Per-tool permissions and project-scoped access.
- Working-directory and filesystem boundaries.
- Command allowlists or approval policies where appropriate.
- Timeouts, output limits, cancellation, and process supervision.
- Approval for destructive, privileged, or externally visible actions.
- Audit records for tool requests, decisions, execution, and results.
- Postcondition checks and bounded retries.
- Safe handling of secrets, credentials, and environment variables.

The permission system, sandboxing model, and platform-specific isolation mechanisms remain implementation work.

## 2. Custom inference engine

ditch-dgpu targets a standalone C++20/C11 native inference engine (`engine/`) with no discrete NVIDIA dependencies (no CUDA, cuBLAS, or TensorRT). The intent is to control the execution path, memory policy, model loading, scheduling, and hardware-specific optimization as one integrated system.

The engine follows an Option A external upstream reference audit against `https://github.com/ggml-org/llama.cpp`. See:

- [Upstream Reference Audit](docs/engine/UPSTREAM_AUDIT.md)
- [Patch Ledger](docs/engine/PATCH_LEDGER.md)
- [Upstream Sync Strategy](docs/engine/UPSTREAM_SYNC.md)
- [Model Support Matrix](docs/engine/MODEL_SUPPORT_MATRIX.md)
- [Security and Parsing](docs/engine/SECURITY_AND_PARSING.md)

The engine prioritizes the model architectures and quantization formats that provide the best practical local-agent experience within thin-laptop resource limits. Broad compatibility is useful, but not at the cost of an unmaintainable runtime or an unusable resource footprint.

### Runtime responsibilities

- Model file loading, validation, and metadata inspection.
- Tokenization and detokenization.
- Transformer graph construction and execution.
- Quantized tensor storage and compute kernels.
- Attention and KV-cache management.
- Sampling, constrained output, and streaming generation.
- Batching and scheduling for interactive agent workloads.
- Memory budgeting and allocation recovery.
- CPU and GPU backend selection.
- A stable internal API for the agent harness.

### Hardware backends

#### Vulkan-capable integrated graphics

The Vulkan backend is intended for supported integrated GPUs in thin laptops.

Areas of work include:

- Device and driver capability discovery.
- Compute pipeline compilation and caching.
- Efficient buffer allocation and shared-memory behavior where available.
- Quantized matrix multiplication and attention kernels.
- Transfer minimization and CPU/GPU workload placement.
- Graceful fallback when a required extension or kernel is unavailable.

Vulkan support must be established per device and driver. A device exposing Vulkan does not automatically imply that every required feature or model operation is accelerated.

#### Snapdragon and ARM64 systems

Snapdragon laptops require a hardware-aware ARM64 execution path.

Planned areas include:

- ARM64 CPU kernels and runtime feature detection.
- Cache-aware and bandwidth-conscious memory access.
- Integration with supported Qualcomm graphics/compute facilities where they are available and justified.
- Vulkan execution on supported Adreno configurations.
- Optional evaluation of dedicated accelerator paths only after public interfaces, driver availability, and measurable benefits are established.

No particular accelerator is assumed to exist across every Snapdragon generation or device.

#### CPU-only systems

CPU inference is a first-class backend, not merely an emergency fallback.

The runtime should:

- Detect available SIMD and matrix instructions at runtime.
- Use architecture-specific kernels behind safe feature checks.
- Tune thread placement for hybrid and heterogeneous CPU topologies.
- Avoid oversubscription and unnecessary memory copies.
- Account for memory bandwidth as well as compute throughput.
- Adapt thread counts and workload scheduling to thermal and power conditions.

#### Apple Silicon and MLX

Apple Silicon laptops are a target unified-memory backend (Metal / MLX design path). This path applies to macOS only and is unvalidated on Linux hosts.

#### Capability-gated NPU and SSD streaming

- **NPU execution** is strictly capability-gated behind runtime hardware and driver probing. No vendor SDK or NPU is assumed present on any device.
- **SSD streaming** is a target memory-budgeting policy for weights and MoE experts that exceed available RAM. Interactive throughput requires real device measurement before any performance claim is made.

### Model architecture and quantization priorities

The initial focus is on modern dense transformer, Mixture-of-Experts (MoE), and Dory 2.0 4B (loops 1..4) compatibility targets on non-NVIDIA hardware. No model weights are stored on disk in this repository, so every architecture remains pending checkpoint validation; see [docs/engine/MODEL_SUPPORT_MATRIX.md](docs/engine/MODEL_SUPPORT_MATRIX.md).

Architectural capabilities to evaluate include:

- Grouped-Query Attention (GQA).
- Rotary Position Embeddings (RoPE).
- SwiGLU and RMSNorm.
- Sliding-window and other attention variants.
- Flash-style attention kernels where supported by the target backend.
- Top-K MoE routing, shared experts, and expert residency policies.
- Looped transformer block execution (Dory 2.0 4B, loops 1..4).
- Latent-attention architectures where supported by model metadata and kernels.

Candidate weight formats include low-bit integer and importance-aware quantizations, alongside higher-precision formats for compatibility and quality comparisons. KV-cache quantization should be evaluated independently from weight quantization.

The supported model list must be based on tested model files and verified outputs, not architecture names alone.

### Memory and resource management

Thin laptops impose strict limits on memory bandwidth, shared system memory, thermal headroom, and sustained power.

The engine should:

- Maintain explicit budgets for weights, KV cache, activations, scratch buffers, and the operating system.
- Avoid duplicating model weights across host and integrated-GPU allocations.
- Use memory mapping and paging strategies only when measurement shows a benefit.
- Reuse graph and activation allocations where execution semantics permit.
- Support context-size limits and predictable memory estimation before loading.
- Handle allocation failure without corrupting model or agent state.
- Adapt execution to battery, thermal, and memory-pressure conditions.

No component should assume all installed RAM is available to the model.

## 3. Visual computer interaction

The system is intended to interact with interfaces that do not expose a suitable structured API. This includes browser workflows and selected desktop tasks.

The visual interaction subsystem should be a first-class tool family within the agent harness, not a disconnected macro recorder.

### Core capabilities

- Capture and interpret the current visible interface.
- Identify controls and relevant regions using visual grounding.
- Navigate between pages and application states.
- Perform mouse, pointer, keyboard, and text-entry actions.
- Support high-level tasks as well as precise low-level actions.
- Extract structured information from visible content.
- Wait for transitions and detect whether an action changed the expected state.
- Validate outcomes using visual assertions and application-specific checks.
- Preserve action traces and relevant evidence for debugging.

### Reliability model

Visual interaction is probabilistic at the perception layer, so execution must be guarded by deterministic checks wherever possible.

The intended action cycle is:

```text
Observe -> Interpret -> Plan -> Act -> Wait -> Observe
    ^                                      |
    +----------- Verify / Recover <--------+
```

The system should avoid blindly replaying coordinates after layout changes. It should re-observe the interface, confirm the target, apply bounded actions, and verify the resulting state. Sensitive actions—such as submitting forms, deleting data, purchasing items, or changing account settings—must follow explicit approval policies.

Browser and desktop interaction will have different adapters and permission scopes, even if they share a common visual-action model.

## 4. User interfaces and device support

The same agent session and task state should be accessible through multiple interaction surfaces.

### Terminal interface

The terminal interface is intended for developers who prefer keyboard-driven workflows.

Planned features:

- Live task and agent status.
- Streaming model output and tool activity.
- Diff and patch inspection.
- Approval prompts and permission visibility.
- Task selection, cancellation, and resume.
- Logs, diagnostics, and resource usage.
- Keyboard-first navigation and accessible terminal rendering.

### Desktop interface

The desktop interface should provide a complete visual workspace for project-level work.

Planned features:

- Project and workspace management.
- Conversation and task history.
- Live execution timeline.
- File tree, editor integration, and diff review.
- Model and runtime configuration.
- Tool permissions and approval controls.
- Visual interaction preview and verification evidence.
- Resource monitoring for CPU, memory, GPU, thermals, and battery.
- Logs, checkpoints, and recovery controls.

### Mobile companion

The mobile experience is intended to complement the laptop-hosted runtime, not duplicate the full inference stack on every phone.

Planned features:

- Pair securely with a laptop.
- Start, inspect, pause, and resume tasks.
- Review plans, diffs, approvals, and validation results.
- Receive task-completion and failure notifications.
- Approve or deny gated operations.
- Send follow-up instructions to an active session.
- View selected logs and execution status.

Remote access must be authenticated and encrypted. Pairing, session authorization, and revocation are required before remote control is enabled.

## Proposed repository organization

The repository structure will follow actual implementation boundaries. A possible layout is:

```text
ditch-dgpu/
├── agent/
│   ├── core/
│   ├── orchestration/
│   ├── context/
│   ├── models/
│   ├── tools/
│   ├── permissions/
│   ├── verification/
│   └── persistence/
├── inference/
│   ├── core/
│   ├── model-loader/
│   ├── tokenizer/
│   ├── graph/
│   ├── kernels/
│   ├── backends/
│   │   ├── cpu/
│   │   ├── vulkan/
│   │   └── arm64/
│   ├── memory/
│   └── sampling/
├── interaction/
│   ├── browser/
│   ├── desktop/
│   ├── vision/
│   └── verification/
├── interfaces/
│   ├── tui/
│   ├── desktop/
│   └── mobile/
├── docs/
├── tests/
├── benchmarks/
└── README.md
```

This is a proposed logical layout, not a claim that these directories already exist. The implementation may use different names or boundaries where that produces a simpler and more maintainable system.

## Implementation roadmap

| Phase | Focus | Exit criteria |
|---|---|---|
| 1. Foundation | Repository structure, architecture boundaries, build system, coding standards | Reproducible development environment and clear module interfaces |
| 2. CPU inference | Model loading, tokenization, basic transformer execution, sampling | Correct local generation on a CPU-only thin laptop |
| 3. Vulkan inference | Device discovery, core compute kernels, memory handling, fallback | Verified GPU inference on a documented integrated-GPU test matrix |
| 4. ARM64 and Snapdragon | ARM64 CPU path and supported graphics/compute integration | Verified builds and model execution on representative Snapdragon laptops |
| 5. Agent core | Task state, planning, context, model interface, persistence | A task can be planned, resumed, and completed through controlled model calls |
| 6. Tool and verification loop | Project tools, shell, Git, tests, review, permissions, repair | A scoped project change can be independently validated and checkpointed |
| 7. Visual interaction | Browser/desktop perception, action execution, state verification | Repeatable visual tasks with evidence and safe failure handling |
| 8. Terminal and desktop UX | Full interactive workflows, observability, approvals, configuration | Complete laptop workflow through both interfaces |
| 9. Mobile companion | Secure pairing, remote task control, approvals, notifications | Authenticated mobile access to a running laptop session |
| 10. Optimization and hardening | Profiling, thermal behavior, memory efficiency, security, release packaging | Stable, measured experience across the declared thin-laptop support matrix |

Phases may overlap, but release claims must follow verified exit criteria.

## Benchmarking and quality gates

Performance must be evaluated on representative thin laptops, not inferred from desktop GPUs or theoretical peak throughput.

### Inference measurements

- Time to first token (TTFT).
- Prompt-processing throughput.
- Decode tokens per second.
- Peak resident memory and accelerator allocation.
- KV-cache growth at increasing context lengths.
- CPU utilization, GPU utilization, and memory bandwidth.
- Energy use, battery drain, temperature, and sustained performance.
- Model load time and backend initialization time.
- CPU fallback performance and recovery behavior.

### Agent measurements

- Task completion rate against explicit acceptance criteria.
- Plan quality and task decomposition accuracy.
- Tool-call validity and permission enforcement.
- Test generation and independent test execution.
- Review findings and regression detection.
- Repair success rate and bounded retry behavior.
- Context size, inference latency, and total task cost.
- Recovery after cancellation, process failure, or device sleep.

### Visual interaction measurements

- Target identification accuracy.
- Action success rate.
- State-transition verification accuracy.
- Recovery from unexpected dialogs and layout changes.
- False-positive completion rate.
- Repeatability across screen sizes, scaling settings, and themes.

Every benchmark report should include the device, CPU, integrated GPU, memory, operating system, driver, compiler, model, quantization, context, runtime settings, and commit revision. Performance claims require reproducible commands and raw results.

## Security and trust boundaries

An autonomous engineering environment can modify source code, execute commands, inspect private project data, and interact with external services. Security is therefore part of the core architecture.

Required design principles:

- Least-privilege tool execution.
- Explicit approval for high-impact actions.
- Separate trusted instructions from untrusted repository and web content.
- Treat model output and visual observations as untrusted.
- Keep credentials out of prompts, logs, and generated artifacts.
- Encrypt mobile pairing and remote sessions.
- Provide cancellation, auditability, and recovery.
- Keep permission decisions in deterministic code rather than model-generated policy.
- Verify generated changes independently before marking work complete.

## Current status

This repository is an early design and integration effort. Update this checklist only when the relevant implementation exists and has been tested.

- [x] Overall product direction documented.
- [x] Thin-laptop hardware scope defined.
- [x] Agent, inference, visual interaction, and interface boundaries designed.
- [ ] Custom CPU inference path implemented and validated.
- [ ] Vulkan backend implemented and validated.
- [ ] Apple Silicon / MLX backend validated (unvalidated on Linux hosts).
- [ ] Snapdragon/ARM64 and capability-gated NPU support implemented and validated.
- [ ] SSD streaming validated under real memory pressure.
- [ ] Dory 2.0 4B (loops 1..4), Dense decoder, and MoE validated against real checkpoints on disk.
- [x] Agent orchestration and persistent task state implemented (via OpenAI-compatible HTTP/SSE adapter).
- [x] Permissioned tool execution and approval-gated edits implemented (`create_file`, `patch_file`, `run_command`).
- [ ] Visual browser and desktop interaction implemented.
- [x] Terminal (`ditch`), desktop (`ditch-desktop` + web UI / Tauri v2 scaffold), and daemon (`ditchd`) interfaces implemented.
- [x] Mobile companion (`app/`) and OTP-based pairing/bearer auth implemented.
- [ ] End-to-end workflows benchmarked on supported thin laptops.

## License

This project is licensed under the **GNU Affero General Public License, version 3 only (AGPL-3.0-only)**. The complete, unmodified license text is provided in [LICENSE](LICENSE).

AGPL-3.0 includes source-disclosure obligations when distributing covered binaries and when users interact with a modified version over a network. Review the license terms before incorporating third-party code or deploying modified network-accessible instances.

---

*An independent project. Hardware, operating-system, and model support are limited to configurations explicitly implemented and tested.*

## Website

The website source is available on the [`website` branch](https://github.com/tirthsaraiya29/ditch-dgpu/tree/website). GitHub Pages publication is pending initial repository Pages activation; the public URL will be `https://tirthsaraiya29.github.io/ditch-dgpu/` once deployment succeeds.


## Build from source

Use the cross-platform build scripts to compile the Rust workspace, Android app, and standalone C++20/C11 engine (`engine/` when present) using device-aware default-on backend detection:

- Windows: `build.bat debug` or `build.bat release`
- Linux/macOS: `./build.sh debug` or `./build.sh release`

See [BUILDING.md](BUILDING.md) for prerequisites, SDK setup, CMake flags, outputs and signing notes.
