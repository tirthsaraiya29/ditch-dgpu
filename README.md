# ditch-dgpu

**A local-first inference engine and autonomous software-engineering harness, built for systems without a discrete GPU.**

ditch-dgpu brings two ideas together:

- **A hardware-aware local inference runtime** built around llama.cpp/ggml, optimized first for Intel hybrid CPUs and integrated Intel Arc graphics.
- **Keel**, a deterministic coding harness that uses replaceable models to plan, implement, test, review, repair, and commit software through controlled engineering workflows.

The long-term goal is a system where the inference engine supplies capable local model execution and Keel turns that capability into a disciplined software-building process. The harness—not the model—owns execution, permissions, state, validation, and the development lifecycle.

> [!WARNING]
> **EARLY DESIGN / SCAFFOLDING**
>
> This repository is currently a design and integration project, not a finished inference engine or autonomous coding product. The existing ditch-dgpu repository contains the inference-engine blueprint. The archived Keel repository contains an alpha vision and Rust workspace scaffolding whose crate entry points are largely placeholders. The combined architecture below describes the intended direction; it must not be read as a list of already implemented features.

## Project direction

Most local inference projects focus on running a model. Most coding agents focus on orchestrating tools around a model. ditch-dgpu aims to connect both sides while keeping the system inspectable, resource-aware, and useful on ordinary integrated-graphics hardware.

The project is organized around three principles:

1. **Local execution first.** Make CPU + integrated GPU inference practical without requiring a discrete GPU. Remote or OpenAI-compatible providers may be supported as optional model adapters, not as a requirement for the core workflow.
2. **Deterministic engineering control.** Models propose plans and changes; a deterministic orchestration layer controls tools, permissions, state transitions, validation, retries, and commits.
3. **Evidence over claims.** Correctness, compatibility, performance, and safety must be demonstrated through reproducible tests and benchmarks. Planned capabilities are labelled as planned until implemented.

## Target platform

The initial hardware target is the **ASUS ExpertBook P5 G2**:

| Component | Initial target |
|---|---|
| CPU | Intel Core Ultra 7 356H hybrid processor |
| GPU | Integrated Intel Arc Xe graphics |
| Memory | 32 GB shared LPDDR5X system memory |
| OS | Fedora Linux (targeting Fedora 45) |
| Inference foundation | llama.cpp + ggml |
| Inference implementation | C++20/23 |
| Orchestration implementation | Rust |
| Build systems | CMake + Ninja; Cargo |

This is an Intel-first optimization target, not a claim of broad hardware support. Capability detection and a reliable CPU fallback are required. Other CPU vendors, GPUs, and operating systems can be considered after the initial platform is stable.

## Combined architecture

The system is intended to have a clear boundary between model execution and engineering orchestration.

```text
                         ditch-dgpu
                              |
             +----------------+----------------+
             |                                 |
             v                                 v
      Inference Runtime                  Keel Harness
       C++ / llama.cpp                    Rust workspace
             |                                 |
     +-------+--------+                +-------+--------+
     |                |                |                |
     v                v                v                v
  CPU backend    Intel Arc backend  Orchestrator    Policy / State
  P/E scheduling Level Zero         and task graph  machine
     |                |                |                |
     +-------+--------+                +-------+--------+
             |                                 |
             v                                 v
       GGUF model runtime                Context / memory
       KV cache / kernels                Tool execution
             |                           Project workspace
             +---------------+           Git integration
                             |                |
                             +-------+--------+
                                     |
                                     v
                         Validated engineering loop
                  Plan -> Implement -> Test -> Review
                       -> Repair -> Verify -> Commit
```

The diagram is the intended architecture, not a description of a completed integration.

### 1. Inference runtime

The inference layer is responsible for loading models, executing graphs, managing memory, and exposing a stable interface to the orchestration layer.

#### CPU execution

The CPU path will be tuned for Intel's hybrid topology:

- Detect P-core/E-core topology at runtime instead of assuming fixed core counts.
- Profile decode placement and thread counts against memory-bandwidth saturation.
- Use available x86 features such as AVX2, FMA, F16C, BMI2, and AVX-VNNI behind runtime feature checks.
- Investigate cache-line-aware repacking for hot quantized matrix-vector operations.
- Preserve CPU execution when GPU initialization or an optional instruction set is unavailable.

#### Intel Arc GPU execution

The GPU path is planned as a staged adoption of Intel Level Zero:

1. **SYCL + Level Zero baseline:** Start with the maintained llama.cpp SYCL backend and establish correctness and performance baselines.
2. **Direct Level Zero hot paths:** Move selected dispatch paths to direct Level Zero operations only where profiling demonstrates meaningful overhead. Evaluate AOT compilation and XMX/DPAS kernels for suitable workloads.
3. **Optional standalone ggml backend:** Consider a lean dedicated Level Zero backend only after kernel coverage, memory behavior, and measured benefits justify the maintenance cost.

Vulkan is not the intended long-term compute path. Removing an existing backend must wait until a working replacement and compatibility review are complete.

#### Shared memory and allocation policy

The CPU and integrated GPU share physical system memory. The runtime should account for that topology rather than treating the iGPU as a discrete PCIe device.

Areas to investigate:

- Memory-mapped GGUF weights and measured page-advice policies.
- Level Zero host/shared allocations and Unified Shared Memory (USM), where supported and beneficial.
- Avoiding redundant host-to-device copies and duplicate weight residency.
- Explicit budgets for model weights, KV cache, activations, scratch buffers, and the operating-system session.
- Safe allocation ceilings and graceful fallback under memory pressure or driver limitations.

The engine must never assume all installed RAM is safely available to the GPU. System-wide changes to GPU memory limits, memory locking, CPU governors, or boot parameters must be opt-in, documented, and reversible.

### 2. Keel orchestration layer

Keel is the model-agnostic software-engineering harness being brought into this repository. Its central design rule is:

**The harness owns the process. The models provide the intelligence.**

A user should be able to describe a software goal and have Keel coordinate a controlled engineering workflow:

1. Analyze the goal and clarify constraints.
2. Produce a detailed engineering plan and architecture.
3. Break the work into reviewable phases.
4. Create or modify the project structure.
5. Implement each phase using a selected model.
6. Generate tests alongside implementation.
7. Have an independent reviewer inspect the tests and changes.
8. Lock finalized tests against model modification.
9. Execute validation independently.
10. Diagnose failures and attempt bounded repairs.
11. Escalate to another configured model when appropriate.
12. Perform visual validation when the task requires it.
13. Commit successfully completed phases.
14. Continue until the defined completion criteria are met.

These are design goals from Keel's original vision. They are not yet implemented end-to-end.

#### Deterministic control and model adapters

Models are replaceable workers, not trusted controllers. The orchestration layer is intended to own:

- Workflow state, task dependencies, checkpoints, and cancellation.
- Model selection, routing, request limits, and context assembly.
- Tool discovery, schemas, permissions, and execution boundaries.
- Project and file access restrictions.
- Test immutability and independent validation.
- Retry budgets, escalation rules, and failure reporting.
- Git diff review, commit boundaries, and audit history.

The local ditch-dgpu runtime is intended to become a first-class model provider for Keel. Other compatible local runtimes and optional remote OpenAI-compatible endpoints may be added through adapters. Provider choice must not change the harness's permission or validation rules.

#### Tool execution and safety

A model-generated instruction is not authorization to execute it. Before a tool runs, the harness should validate its schema, permission, scope, preconditions, and resource limits. Destructive or externally visible actions should require explicit policy approval. Execution results should be checked against postconditions, with bounded retries and rollback where safe.

The exact permission model, sandboxing strategy, and platform-specific isolation mechanisms remain implementation work.

### 3. Context and project memory

The context layer is intended to provide relevant project information without blindly sending entire repositories to every model.

Planned areas include:

- Project-aware context selection and bounded prompt assembly.
- File and symbol discovery.
- Conversation and task state persistence.
- Context-window and KV-cache budgeting.
- Reusable summaries tied to repository revisions.
- Explicit separation between trusted project instructions, untrusted repository content, and model output.

Context selection must be inspectable and must not silently turn repository content into executable instructions.

## Model and runtime priorities

The initial model focus is modern dense transformer and Mixture-of-Experts (MoE) families, subject to upstream llama.cpp support and actual model-format compatibility.

Architectural capabilities to evaluate include:

- GQA, RoPE, SwiGLU, and RMSNorm.
- Sliding-window attention and Flash Attention where supported.
- Top-K MoE routing, shared experts, and expert-cache policies.
- DeepSeek-style Multi-Head Latent Attention (MLA), where supported.
- Modern BPE and SentencePiece tokenization paths.

Candidate quantization formats include IQ2/IQ3/IQ4 families, Q4_K/Q5_K/Q6_K, Q8_0, FP16/BF16, and FP8 KV-cache formats where supported by the runtime and kernels. The final set will be decided by compatibility, correctness, and measurement.

## Runtime optimization roadmap

The inference engine will investigate the following incrementally:

- **Static execution structures:** Reuse graph and activation allocations across decode steps when runtime semantics permit.
- **Fused operators:** Explore normalization + quantization, QKV projection + RoPE + KV writes, SwiGLU, and residual + normalization fusion.
- **Paged KV cache:** Reduce fragmentation and improve long-context allocation; evaluate quantized KV formats and MLA latent caching.
- **Speculative decoding:** Preserve compatible upstream NextN/MTP support and evaluate draft methods such as DFlash when model support is available.
- **MoE expert caching:** Keep frequently used/shared experts resident where beneficial while accounting for memory pressure and routing misses.
- **Hybrid scheduling:** Assign work according to measured kernel performance, transfer costs, memory pressure, and device capabilities.

No optimization should be enabled merely because its theoretical speedup looks attractive. Each requires correctness validation and repeatable comparison with a baseline.

## Rust workspace and planned component boundaries

Keel's archived workspace defines these crate boundaries:

| Crate | Intended responsibility |
|---|---|
| `keel-core` | Orchestration, workflow state, policy, and events |
| `keel-models` | Model-provider abstractions and adapters |
| `keel-context` | Context assembly, memory, and KV/context budgeting |
| `keel-tools` | Tool definitions, permissions, and execution |
| `keel-project` | Project discovery, workspace operations, and file management |
| `keel-git` | Git status, diff review, and commit operations |
| `keel-platform` | Platform-specific capabilities and process integration |
| `keel-gui` | Desktop user interface |
| `keel-cli` | Command-line interface |

The archived Keel repository currently contains workspace manifests and minimal crate entry points. These names document the starting structure and intended separation; they do not imply that the components are complete.

## Proposed combined repository layout

The exact layout will follow the code that is actually migrated and validated. A possible separation is:

```text
ditch-dgpu/
├── inference/                 # C++ inference engine and llama.cpp/ggml integration
│   ├── backends/
│   │   ├── cpu/
│   │   └── level-zero/
│   ├── core/
│   ├── models/
│   └── tools/
├── keel/                      # Rust orchestration workspace
│   └── crates/
│       ├── keel-core/
│       ├── keel-models/
│       ├── keel-context/
│       ├── keel-tools/
│       ├── keel-project/
│       ├── keel-git/
│       ├── keel-platform/
│       ├── keel-gui/
│       └── keel-cli/
├── docs/
├── tests/
├── benchmarks/
├── CMakeLists.txt
├── Cargo.toml
└── README.md
```

This is a proposed logical layout, not a claim that these directories already exist. Upstream llama.cpp/ggml structure should be retained where it reduces maintenance cost.

## Integration roadmap

| Phase | Scope | Exit criteria |
|---|---|---|
| 1. Consolidation | Review Keel's workspace, preserve its design, establish the combined repository structure | Clear ownership boundaries; no false feature-completion claims |
| 2. Inference baseline | Pin upstream llama.cpp, build on the target Fedora system, record CPU and SYCL/Level Zero baselines | Reproducible build, model loading, and benchmark baseline |
| 3. Keel foundation | Implement workflow state, model-provider interface, project context, and CLI | A minimal end-to-end task can be planned and persisted |
| 4. Local model integration | Connect Keel to the ditch-dgpu inference runtime through a stable provider interface | Keel can submit requests to a local model and handle bounded responses |
| 5. Safe tool loop | Implement scoped tools, permission checks, independent tests, review, and bounded repair | A small project change can be validated and committed under policy |
| 6. Hardware optimization | Improve CPU scheduling, Level Zero kernels, memory management, and model execution | Repeatable end-to-end gains without correctness or stability regressions |
| 7. Desktop experience | Build the GUI, observability, configuration, and recovery workflows | Usable desktop workflow with transparent state and controls |

## Build and development

The initial inference milestone is to build and benchmark a minimally modified upstream llama.cpp checkout on the target Fedora system. The orchestration workspace will be built with the Rust toolchain pinned by the repository.

Planned toolchain:

- Fedora Intel compute runtime and Level Zero packages.
- Intel oneAPI compiler/SYCL components for the initial SYCL-based stage.
- CMake, Ninja, and a supported C++ compiler.
- Level Zero loader and development headers for direct backend work.
- `ocloc` for ahead-of-time Intel GPU kernel experiments.
- Rust toolchain and Cargo for Keel.
- Git for source control and phase-level commits.

Package names, compiler versions, CMake options, and upstream backend flags are version-sensitive. Tested build instructions will be added only after validation against a pinned upstream revision and the target hardware. Design-note flags are not a validated build recipe.

## Benchmarking and verification

Every optimization must be compared against a recorded baseline using the same model, quantization, context, prompt, batch settings, power profile, and software stack.

### Inference measurements

1. **Decode throughput:** tokens/second at batch size 1, including long-context behavior.
2. **Prefill throughput and TTFT:** prompt-processing performance at multiple prompt lengths.
3. **Effective memory bandwidth:** estimated from model bytes read per generated token and measured decode rate.
4. **Memory footprint:** peak RSS, GPU allocation accounting, KV-cache size, and evidence of duplicated allocations.
5. **Stability:** OOM events, driver resets, thermal/power throttling, and long-run behavior.
6. **Speculative decoding:** accepted draft tokens and net speedup over non-speculative decoding.
7. **Build footprint:** binary size and build time compared with upstream.

### Harness measurements

- Plan quality and task decomposition accuracy.
- Tool-call validity and policy-denial correctness.
- Test generation, test immutability, and independent test execution.
- Repair success rate and bounded retry behavior.
- Context size, tokens consumed, and model latency per phase.
- Commit traceability and reproducibility from a clean checkout.
- Failure recovery, cancellation, and partial-work preservation.

Useful inference tools include `llama-bench`, `intel_gpu_top`, `/proc/<pid>/status`, and `/proc/<pid>/smaps`. Benchmark reports should record hardware, kernel, driver, compiler, commit, model, and runtime settings. Harness reports should record model/provider versions, prompts or task specifications where appropriate, tool traces, policy decisions, and test results without leaking secrets.

## Engineering principles

- **Correctness before speed:** a faster incorrect kernel or an unverified code change is a regression.
- **Harness over model:** models can propose; deterministic code controls execution and authorization.
- **Least privilege:** tools receive only the access required for the current task.
- **Independent verification:** the model that writes a change must not be the sole authority deciding that it works.
- **Safe defaults:** memory ceilings, system tuning, destructive tools, and external actions require explicit policy.
- **Graceful fallback:** unsupported GPU features must not prevent CPU inference; unavailable model providers must not corrupt workflow state.
- **Reproducibility:** performance and reliability claims require commands, environment details, and raw results.
- **Upstream awareness:** track the base llama.cpp revision and local patches for maintainability and regression diagnosis.

## Current status

- [x] Inference-engine design direction documented.
- [x] Keel's original vision and Rust crate boundaries reviewed.
- [ ] Keel workspace migrated into this repository.
- [ ] llama.cpp baseline pinned and reproducibly built on the target machine.
- [ ] CPU and Intel Arc inference paths validated.
- [ ] Keel orchestration state machine implemented.
- [ ] Local inference provider integrated with Keel.
- [ ] Permissioned tool execution and independent verification implemented.
- [ ] End-to-end coding workflow demonstrated and benchmarked.

The checklist reflects repository state and should be updated only when the corresponding work is present and verified.

## License

This project is licensed under the **MIT + NO CLAUDE License (MITNC-1.0)**. It grants MIT-style permissions subject to the exclusions and conditions defined in [LICENSE](LICENSE). The license explicitly reserves rights against Anthropic and the defined excluded parties, including use of the work for training, evaluation, distillation, or other excluded purposes. It is a custom source-available license, not an OSI-approved open-source license. Read [LICENSE](LICENSE) for the complete terms.

---

*This project is an independent engineering effort and is not affiliated with, endorsed by, or sponsored by Intel, llama.cpp, or Anthropic.*

## Website

[Visit my website](https://tirthsaraiya.vercel.app)
