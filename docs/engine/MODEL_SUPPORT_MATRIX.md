# Model Support Matrix

This matrix distinguishes target model architectures from validated model checkpoints. No model weights are stored in this repository or on the current development host, so no checkpoint is claimed as end-to-end validated here.

## Status Vocabulary

- **Target:** Architectural goal documented; implementation or checkpoint validation incomplete.
- **Pending checkpoint validation:** Design or execution path is targeted, but no real weight file has been loaded, executed, and numerically verified on disk.
- **Validated:** Verified against a pinned real checkpoint with recorded device, quantization, context length, and reproducible test output.

## Architecture Support Matrix

| Architecture | Key Characteristics | Target Backends (non-NVIDIA) | Checkpoint on Disk | Validation Status |
|---|---|---|---|---|
| **Dense decoder** | Standard transformer decoder (GQA, RoPE, RMSNorm, SwiGLU) | CPU SIMD (x86_64/ARM64), Vulkan iGPU, Apple Silicon / MLX (unvalidated on Linux) | None | Pending checkpoint validation |
| **Mixture-of-Experts (MoE)** | Top-K routing, shared/routed experts, memory-budgeted expert residency, SSD streaming target | CPU SIMD, Vulkan iGPU, SSD streaming (when weights exceed RAM), Apple Silicon / MLX (unvalidated on Linux) | None | Pending checkpoint validation |
| **Dory 2.0 4B** | Looped transformer execution (loops 1..4) targeting non-NVIDIA thin laptops | CPU SIMD, Vulkan iGPU, capability-gated NPU (when present and validated), SSD streaming, Apple Silicon / MLX (unvalidated on Linux) | None | Pending checkpoint validation |

## Backend Availability Notes

- **CPU (x86_64 / ARM64):** Primary baseline and fallback path. Runtime SIMD dispatch is required so builds remain portable.
- **Vulkan (integrated GPU):** Device-aware and capability-gated. Availability of Vulkan does not imply full operator coverage for a given driver.
- **Apple Silicon / MLX:** Target backend for macOS Apple Silicon unified-memory hardware. Cannot be built or validated on Linux hosts.
- **NPU (capability-gated):** Opt-in only after runtime hardware/driver probing succeeds. Never assumed present across Snapdragon or other laptop SKUs.
- **SSD streaming:** Target memory-policy option for models or MoE experts that exceed available RAM. Requires real throughput and latency measurements before claiming interactive speeds.
- **NVIDIA / CUDA / cuBLAS / TensorRT:** Explicitly excluded from product scope.

## Validation Requirements Before Updating Status to "Validated"

Before marking any row **Validated**, record:

1. Exact model identifier, revision/hash, and quantization format.
2. Hardware details (CPU, iGPU/SoC, RAM, OS, driver, compiler).
3. Exact command and commit SHA used to run the check.
4. Numerical/output sanity check and memory footprint results (TTFT, decode throughput, peak RSS).
