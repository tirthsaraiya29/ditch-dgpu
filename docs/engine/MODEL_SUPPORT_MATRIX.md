# Model Support Matrix

This matrix distinguishes metadata/architecture support and synthetic unit-test coverage from end-to-end validated model checkpoints. No real GGUF weight files are loaded in repository tests, so no checkpoint is claimed as end-to-end validated here.

## Status Vocabulary

- **Target:** Architectural goal documented; implementation or checkpoint validation incomplete.
- **Pending checkpoint validation:** Metadata parsing, architecture profile, memory planning, and synthetic/unit tests are implemented, but no real weight file has been loaded, executed, and numerically verified end-to-end on disk.
- **Validated:** Verified against a pinned real checkpoint with recorded device, quantization, context length, and reproducible test output.

## Architecture Support Matrix

All families below are classified from GGUF metadata (`general.architecture`, `general.name`, `rope.*`, `expert_count`, `attention.sliding_window`, `ssm.*`) via `engine/src/arch/registry.cpp` and `engine/src/model/gguf_loader.cpp`.

| Architecture / Family | Representative Models | Key Characteristics | Target Backends (non-NVIDIA) | Validation Status |
|---|---|---|---|---|
| **Dense decoder** | Standard Llama-style checkpoints | GQA, RoPE, RMSNorm, SwiGLU | CPU SIMD (x86_64/ARM64), Vulkan iGPU, Apple Silicon / MLX | Pending checkpoint validation |
| **Qwen 3 / Qwen 3.8** | `qwen3`, `qwen3moe`, `qwen3.8-27b` | Dense or MoE top-K routing, long-context RoPE, RMSNorm, SwiGLU | CPU SIMD, Vulkan iGPU, SSD streaming for oversized MoE, MLX | Pending checkpoint validation |
| **Qwen 4** | `qwen4`, `qwen4moe`, `qwen4-35b` | Dense or MoE top-K routing, memory-budgeted expert residency | CPU SIMD, Vulkan iGPU, SSD streaming for oversized MoE, MLX | Pending checkpoint validation |
| **Gemma 4** | `gemma4` | Sliding-window + global attention, GeGLU, logit softcap | CPU SIMD, Vulkan iGPU, MLX | Pending checkpoint validation |
| **Mellum** | `mellum` | Dense code-tuned decoder | CPU SIMD, Vulkan iGPU, MLX | Pending checkpoint validation |
| **Mamba / Mamba 2** | `mamba`, `mamba2` | SSM selective scan + conv1d recurrent state (`ssm.*` metadata) | CPU SIMD, Vulkan iGPU, MLX | Pending checkpoint validation |
| **Ornith** | `ornith` | Metadata-driven profile with family defaults | CPU SIMD, Vulkan iGPU, MLX | Pending checkpoint validation |
| **Inkling 2** | `inkling2`, `inkling2-mini` | Metadata-driven profile with compact memory budget defaults | CPU SIMD, Vulkan iGPU, MLX | Pending checkpoint validation |
| **Dory 2.0** | `dory`, `dory2`, `nemotron_dory` | Looped transformer execution (loops 1..4) with per-loop recurrent state | CPU SIMD, Vulkan iGPU, capability-gated NPU, SSD streaming, MLX | Pending checkpoint validation |

## GGUF Quantization & Tensor Type Coverage

| Type | Parser & Checked Sizing | Reference Dequant/Dot | AVX2 + FMA Kernel |
|---|---|---|---|
| `F32`, `F16`, `BF16`, `I8` | Yes | Yes (`f16`/`bf16` exact helpers) | `F32` dot (`hsum_ps` shuffle reduction) |
| `Q8_0` (34B GGUF block) | Yes | Yes | Yes (`cpu_dot_gguf_q8_0_f32_avx2`) |
| `Q4_0` (18B GGUF block) | Yes | Yes | Yes (`cpu_dot_gguf_q4_0_f32_avx2`) |
| `Q4_K` (144B), `Q6_K` (210B) | Yes | Yes | Planned (scalar reference active) |
| `Q8_K` (292B) | Yes | Yes | Yes (`cpu_dot_q8_k_f32_avx2`) |
| `Q4_1`, `Q5_0`, `Q5_1`, `Q5_K`, `IQ2_XXS`, `IQ3_S`, `IQ4_XS` | Yes | Planned | Planned |

## Memory Residency Policies

`compute_memory_plan()` in `engine/src/arch/registry.cpp` enforces `reserve_bytes` for OS stability and selects:

- **`FullRam`:** weights + KV/recurrent state fit inside usable RAM budget.
- **`HybridKvBudget`:** weights fit in RAM while KV cache is capped to the remaining usable budget.
- **`SsdStreamExperts`:** oversized MoE/dense weights exceed usable RAM and trigger SSD expert streaming budget mode.

## Backend Availability Notes

- **CPU (x86_64 / ARM64):** Primary baseline with runtime SIMD dispatch, physical-core `recommended_threads()` scaling (`performance`/`balanced`/`battery`/`quiet`), and adaptive spin-wait `ThreadPool`.
- **Vulkan (integrated GPU):** Device-aware probing and capability gating. Compute shader dispatch is not yet implemented.
- **Apple Silicon / MLX:** Target backend for macOS Apple Silicon unified-memory hardware. Cannot be built or validated on Linux hosts.
- **NPU (capability-gated):** Opt-in only after runtime hardware/driver probing succeeds.
- **NVIDIA / CUDA / cuBLAS / TensorRT:** Explicitly excluded from product scope.

## Validation Requirements Before Updating Status to "Validated"

Before marking any row **Validated**, record:

1. Exact model identifier, revision/hash, and quantization format.
2. Hardware details (CPU, iGPU/SoC, RAM, OS, driver, compiler).
3. Exact command and commit SHA used to run the check.
4. Numerical/output sanity check and memory footprint results (TTFT, decode throughput, peak RSS).
