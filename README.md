# ditch-dgpu

**A lean, hardware-focused llama.cpp fork for running modern local LLMs without a discrete GPU.**

ditch-dgpu explores how far a modern Intel hybrid CPU and integrated Arc GPU can go when inference is designed around shared system memory, low-overhead GPU dispatch, and bandwidth-efficient kernels.

The initial target is the **ASUS ExpertBook P5 G2** with an **Intel Core Ultra 7 356H**, Intel Arc Xe integrated graphics, and **32 GB unified LPDDR5X memory**, running **Fedora Linux**. The goal is a focused inference engine, not a general-purpose distribution carrying every llama.cpp backend and legacy model path.

> **Status: design and implementation blueprint.** Performance figures and optimization gains in the design notes are targets or hypotheses, not verified results. APIs, driver support, compiler flags, and hardware behavior must be validated against the actual upstream revision and target machine.

## Objectives

- Run modern dense transformer and Mixture-of-Experts (MoE) models on CPU + Intel Arc iGPU.
- Avoid requiring a discrete GPU or needlessly duplicating model weights across host/device allocations.
- Keep CPU inference first-class, with topology-aware scheduling for Intel P-cores and E-cores.
- Specialize only where profiling demonstrates a real benefit.
- Reduce unnecessary backend, architecture, and quantization complexity without breaking required model compatibility.
- Publish reproducible benchmarks rather than unqualified tokens-per-second claims.

## Initial target platform

| Component | Target |
|---|---|
| CPU | Intel Core Ultra 7 356H, hybrid topology |
| GPU | Integrated Intel Arc Xe graphics |
| Memory | 32 GB shared LPDDR5X |
| OS | Fedora Linux (targeting Fedora 45) |
| Language | C++20/23 |
| Foundation | llama.cpp + ggml |
| GPU compute direction | Intel Level Zero, introduced in stages through the SYCL baseline |
| Build | CMake + Ninja |

The project is Intel-first. Other platforms are not an initial optimization target, but capability detection and safe fallback behavior remain essential.

## Architecture

### CPU backend

The CPU path will be tuned for the target hybrid processor:

- Detect P-core/E-core topology at runtime instead of assuming fixed core counts.
- Profile decode placement and thread counts against memory-bandwidth saturation.
- Use available x86 features such as AVX2, FMA, F16C, BMI2, and AVX-VNNI behind proper feature checks.
- Investigate 64-byte cache-line-aware, load-time repacking for hot quantized matrix-vector operations.
- Keep CPU execution functional when GPU initialization or an optional instruction set is unavailable.

### Intel Arc GPU backend: staged Level Zero adoption

A full custom backend is not the first milestone. The proposed progression is:

1. **Stage 1 — SYCL + Level Zero baseline.** Start with llama.cpp's maintained SYCL backend and validate its Level Zero integration. Establish correctness and performance baselines before replacing working components.
2. **Stage 2 — Direct Level Zero hot paths.** Move selected dispatch paths to direct Level Zero operations where profiling demonstrates meaningful overhead. Evaluate immediate command lists, AOT kernel compilation with ocloc, and Xe Matrix Extensions (XMX/DPAS) for suitable prefill workloads.
3. **Stage 3 — Optional standalone backend.** Consider a lean ggml-levelzero backend only after required kernels, memory behavior, and performance benefits are demonstrated. This is an optional end state, not a prerequisite.

Vulkan is not the intended long-term compute path. Any backend removal must follow a working replacement and a compatibility review.

### Shared memory and Unified Shared Memory

The CPU and integrated GPU share physical system memory. The engine should exploit that topology instead of treating the iGPU as a discrete PCIe device.

Areas to investigate:

- Memory-mapped GGUF weights, using mmap and measured page-advice policies.
- Level Zero host/shared allocations and Unified Shared Memory (USM), where supported and beneficial.
- Avoiding redundant host-to-device copies and duplicate weight residency.
- Explicit budgets for model weights, KV cache, activations, scratch buffers, and the operating-system session.
- Safe allocation ceilings and graceful fallback when the driver or kernel cannot provide the requested memory.

System-wide changes to GPU memory limits, memory locking, CPU governors, or boot parameters must be opt-in, documented, and reversible. The engine must never assume all installed RAM is safely available to the GPU.

### Model and quantization focus

The initial focus is modern transformer and MoE families, including Llama, Qwen, Gemma, Mistral, Phi, and DeepSeek variants, subject to upstream support and actual model-format compatibility.

Priority capabilities:

- GQA, RoPE, SwiGLU, and RMSNorm.
- Sliding-window attention and Flash Attention where supported.
- Modern top-K MoE routing, shared experts, and expert-cache policies.
- DeepSeek-style Multi-Head Latent Attention (MLA), where supported.
- Modern BPE and SentencePiece tokenization paths.

Candidate quantization formats include IQ2/IQ3/IQ4 families, Q4_K/Q5_K/Q6_K, Q8_0, FP16/BF16, and FP8 KV-cache formats where supported by the runtime and kernels. Q4_0 may be retained for KV-cache use cases. The final set will be determined by correctness, compatibility, and measurements—not by a whitelist alone.

## Runtime optimization roadmap

The engine will investigate these incrementally:

- **Static execution structures:** Reuse graph and activation allocations across decode steps when model shape and runtime semantics permit.
- **Fused operators:** Explore normalization + quantization, QKV projection + RoPE + KV writes, SwiGLU, and residual + normalization fusion.
- **Paged KV cache:** Reduce fragmentation and improve long-context allocation; evaluate quantized KV formats and MLA latent caching.
- **Speculative decoding:** Preserve compatible upstream NextN/MTP support and evaluate external draft methods such as DFlash when model support is available.
- **MoE expert caching:** Keep frequently used/shared experts resident where beneficial while accounting for memory pressure and routing misses.
- **Hybrid scheduling:** Assign work according to measured kernel performance, transfer costs, memory pressure, and device capabilities.

No optimization should be enabled merely because its theoretical speedup looks attractive. Each requires correctness validation and a repeatable comparison with baseline behavior.

## Proposed repository layout

~~~text
ditch-dgpu/
├── CMakeLists.txt
├── include/
│   ├── engine.h
│   └── gguf_loader.h
├── core/
│   ├── graph_static.cpp
│   ├── kv_paged.cpp
│   ├── memory_governor.cpp
│   ├── scheduler_hybrid.cpp
│   └── speculative.cpp
├── models/
│   ├── arch_dense_modern.cpp
│   ├── arch_moe_modern.cpp
│   └── arch_mla_deepseek.cpp
├── backends/
│   ├── cpu/
│   └── level_zero/
└── tools/
    ├── engine-cli.cpp
    └── engine-bench.cpp
~~~

This is a proposed logical layout, not a claim that these files already exist. Retain upstream structure where it reduces maintenance cost; reshape directories as working implementations justify it.

## Implementation phases

| Phase | Work | Exit criteria |
|---|---|---|
| 1. Baseline and reduction | Pin upstream; identify required models, tokenizers, quantizations, and backends | Reproducible build and benchmark baseline; no unsupported compatibility removal |
| 2. CPU and memory foundation | Topology detection, CPU profiling, mmap/allocation accounting, repacking experiments | Correctness preserved and measurable improvement |
| 3. Intel GPU path | Working SYCL/Level Zero baseline; measured direct Level Zero hot paths and AOT experiments | Stable GPU inference, verified memory behavior, repeatable gains |
| 4. Hybrid inference | CPU/GPU scheduling, KV-cache work, MoE residency, speculative decoding | End-to-end gains across representative dense and MoE models without correctness or stability regressions |

## Build and development

The first milestone is to build and benchmark a minimally modified upstream llama.cpp checkout on the target Fedora system. Record exact toolchain and package versions with every result.

The planned toolchain includes:

- Fedora Intel compute runtime and Level Zero packages.
- Intel oneAPI compiler/SYCL components for the initial SYCL-based stage.
- CMake, Ninja, and a supported C++ compiler.
- Level Zero loader and development headers for direct backend work.
- ocloc for ahead-of-time Intel GPU kernel experiments.

Package names, compiler versions, CMake options, and upstream backend flags are version-sensitive. Tested build instructions will be added only after validation against a pinned upstream revision and the target hardware. Draft flags from the design notes are not a validated build recipe.

## Benchmarking and verification

Every optimization must be compared against a recorded baseline using the same model, quantization, context, prompt, batch settings, power profile, and software stack.

Required measurements:

1. **Decode throughput:** tokens/second at batch size 1, including long-context behavior.
2. **Prefill throughput and TTFT:** prompt-processing performance at multiple prompt lengths.
3. **Effective memory bandwidth:** estimated from model bytes read per generated token and measured decode rate.
4. **Memory footprint:** peak RSS, GPU allocation accounting, KV-cache size, and evidence of duplicated allocations.
5. **Stability:** OOM events, driver resets, thermal/power throttling, and long-run behavior.
6. **Speculative decoding:** accepted draft tokens and net speedup over non-speculative decoding.
7. **Build footprint:** binary size and build time compared with upstream.

Useful tools include llama-bench, intel_gpu_top, /proc/<pid>/status, and /proc/<pid>/smaps. Each benchmark report should include hardware, kernel, driver, compiler, commit, model, and runtime settings.

## Engineering principles

- **Correctness before speed:** a faster incorrect kernel is a regression.
- **Measure before removing:** prune upstream scope only when workload requirements and tests justify it.
- **Safe defaults:** memory ceilings, governors, boot parameters, and memory locking remain explicit operator choices.
- **Graceful fallback:** unsupported GPU features must not prevent CPU inference.
- **Reproducibility:** performance claims require commands, environment details, and raw results.
- **Upstream awareness:** track the base revision and local patches for maintainability and regression diagnosis.

## License

This project is intended to use **MITNC 1.0**. The repository's LICENSE file is the authoritative source for the license terms.

---

*ditch-dgpu is an experimental engineering project. It is not affiliated with or endorsed by Intel or the llama.cpp maintainers.*
