# Upstream Reference Audit (`llama.cpp`)

**Strategy:** Option A (external upstream reference audit; no vendored fork required in this repository).
**Upstream URL:** `https://github.com/ggml-org/llama.cpp`
**Upstream License:** MIT
**Project License:** All Rights Reserved (Proprietary)

## Offline and Pinned-Revision Policy

Network access or an upstream clone is not required to build, test, or work in `ditch-dgpu`. When an operator or maintainer performs an audit or sync with network access:

1. Clone `https://github.com/ggml-org/llama.cpp` to a temporary external directory outside this repository.
2. Check out a specific tagged release or full 40-character commit SHA. Do not audit against a floating `master` branch tip.
3. Record the exact commit SHA, tag (if any), audit date, and reviewer in [PATCH_LEDGER.md](PATCH_LEDGER.md).
4. Document any file-level adaptation, divergence, or rejection before bringing ideas or MIT-licensed code into `engine/`.

Because this repository is offline during local development when no clone is present, no upstream commit SHA is claimed as audited until recorded in [PATCH_LEDGER.md](PATCH_LEDGER.md).

## Keep / Modify / Remove Matrix

`ditch-dgpu` targets thin laptops with integrated graphics, CPU-only compute, Apple Silicon (unified memory), and capability-gated NPU execution paths. Discrete NVIDIA stacks and unrelated legacy targets are excluded.

| Component / Area | Disposition | Rationale |
|---|---|---|
| CPU SIMD kernels (AVX2, AVX-512, NEON, runtime dispatch) | **Keep / Reference** | First-class execution path for CPU-only and fallback laptops. |
| Quantized tensor block layouts and reference dot-product vectors | **Keep / Reference** | Required for compatibility with standard low-bit integer weight formats and numerical regression checks. |
| Tokenizer safeguards (bounds checks, vocab validation, special-token handling) | **Keep / Reference** | Prevents out-of-bounds reads and malformed-token bugs on untrusted model files. |
| Model loading validation checks (header bounds, tensor offset/size overflow checks) | **Keep / Modify** | Tighten with checked integer arithmetic and strict caps for untrusted local files; see [SECURITY_AND_PARSING.md](SECURITY_AND_PARSING.md). |
| Dense decoder and MoE graph/operator semantics | **Keep / Modify** | Baseline architecture reference alongside Dory 2.0 4B looped-block execution semantics. |
| Vulkan compute patterns for integrated GPUs | **Modify** | Adapt for shared-memory thin laptops and graceful CPU fallback when required extensions are absent. |
| Apple Silicon unified-memory path (Metal / MLX integration design) | **Modify** | Target macOS Apple Silicon only; unvalidated on Linux hosts. |
| SSD-backed weight streaming / mmap paging | **Modify** | Make streaming policy explicit and memory-budgeted rather than assuming all weights fit in RAM. |
| Capability-gated NPU hooks | **Modify** | Probe runtime capabilities explicitly; never assume a vendor SDK or NPU is present. |
| CUDA (`ggml-cuda`), cuBLAS, cuDNN, TensorRT, NVCC build paths | **Remove** | Discrete NVIDIA GPUs are outside product scope. Enforced by `scripts/check-no-cuda.sh` in CI. |
| Documented legacy-only architectures and unused vendor backends | **Remove** | Reduces attack surface, build complexity, and maintenance burden for thin-laptop targets. |
| Bundled standalone HTTP servers with broad bind defaults | **Remove** | Inference stays behind the `ditch-dgpu` C/C++ boundary and loopback-only local control rules. |

## Verification Gate

- Every upstream-derived algorithm or test vector integrated into `engine/` must carry an entry in [PATCH_LEDGER.md](PATCH_LEDGER.md).
- Every change must pass `scripts/check-no-cuda.sh` (when present in CI) to ensure zero CUDA/cuBLAS/TensorRT references enter the engine.
- License notices must remain accurate in [../../THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
