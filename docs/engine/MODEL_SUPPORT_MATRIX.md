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
| `F32`, `F16`, `BF16`, `I8` | Yes | Yes (`f16`/`bf16` exact helpers; `BF16` weights and alignment-safe `F32`/`F16`/`BF16` rows in `model_runner`; known gaps in `ENG-010`: missing biases, Gemma scaling/softcap, and fused QKV handling pending) | `F32` dot (`hsum_ps` shuffle reduction) |
| `Q8_0` (34B GGUF block) | Yes | Yes | Yes (`cpu_dot_gguf_q8_0_f32_avx2`) |
| `Q4_0` (18B GGUF block) | Yes | Yes | Yes (`cpu_dot_gguf_q4_0_f32_avx2`) |
| `Q4_K` (144B), `Q6_K` (210B) | Yes | Yes | Yes (`cpu_dot_q4_k_f32_avx2`, `cpu_dot_q6_k_f32_avx2`) |
| `Q8_K` (292B) | Yes | Yes | Yes (`cpu_dot_q8_k_f32_avx2`) |
| `Q2_K`, `Q3_K`, `Q4_1`, `Q5_0`, `Q5_1`, `Q5_K`, `IQ1_S`, `IQ1_M`, `IQ2_XXS`, `IQ2_XS`, `IQ2_S`, `IQ3_XXS`, `IQ3_S`, `IQ4_NL`, `IQ4_XS` | Yes | Planned (rejected by `assess_engine_support`) | Planned |

## Runtime Features Added (Synthetic Unit-Tested)

- **Header-only GGUF discovery:** `crates/ditch-core/src/model_catalog.rs` and `ditch_engine_probe_gguf_header()` inspect only header prefixes (4 MiB cap in Rust scanner) without loading model weights into RAM, with symlink-escape and path-traversal rejection.
- **KV cache compression:** `KvQuantMode` supports `F32` (default), `F16` (~2x smaller), and `Q8_0` (~3.76x smaller per block). `KvSession` resets automatically when `kv_model_path` or `kv_mode` changes.
- **Operator kernels:** AVX2+FMA `cpu_rmsnorm` (guarded by OSXSAVE/XCR0 checks), `cpu_geglu`, precomputed RoPE cos/sin tables including `cpu_rope_apply_table_interleaved`, `cpu_conv1d_step`, `cpu_ssm_selective_scan_step`, `cpu_softmax_f32`, Gemma 4 `logit_softcap`, persistent-RNG `sample_token(..., rng)`, and O(V) `partial_sort` top-k sampling.
- **Embedded tokenizer vocab:** `Tokenizer::load_vocab()` loads GGUF token lists, scores, explicit BPE merges, and `specials_override`. **Known limitation (`ENG-008`):** `tokenizer.cpp` encode path does not yet map spaces/bytes to SentencePiece `▁` or GPT-2 byte-level unicode (`U+0100..U+0143`) during encoding; decode-side helpers exist but encode mapping is pending.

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
