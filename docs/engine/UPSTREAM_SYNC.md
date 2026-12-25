# Upstream Sync Strategy

This document defines how `ditch-dgpu` tracks and reviews updates from `https://github.com/ggml-org/llama.cpp` under Option A (external reference audit).

## Sync Cadence

Syncing is deliberate and milestone-driven, not automatic. Evaluate upstream updates when:

- A security fix affects model-file parsing, tokenizer bounds, or quantized tensor loading.
- A CPU SIMD kernel fix improves correctness or performance on thin-laptop x86_64 or ARM64 targets.
- A Vulkan or unified-memory bug fix applies to integrated graphics.
- A quantization format or architecture requirement changes.

## Sync Procedure

1. **Prepare an isolated clone** outside this repository (requires network access):
   ```sh
   git clone --filter=blob:none https://github.com/ggml-org/llama.cpp /tmp/llama.cpp-ref
   git -C /tmp/llama.cpp-ref checkout <pinned-tag-or-40-char-sha>
   ```
2. **Diff against the last recorded SHA** in [PATCH_LEDGER.md](PATCH_LEDGER.md).
3. **Triage changes** against the Keep / Modify / Remove matrix in [UPSTREAM_AUDIT.md](UPSTREAM_AUDIT.md).
   - Ignore CUDA, cuBLAS, TensorRT, and legacy-only architecture changes.
   - Flag parsing, bounds-checking, overflow, and tokenizer fixes as high priority.
4. **Apply narrowly** to the corresponding `engine/` component without pulling in unused backends or server code.
5. **Verify locally and in CI:**
   - Run CMake build and CTest across enabled targets.
   - Run sanitizer builds (`engine-sanitizers.yml`: ASan, UBSan, LSan).
   - Run `scripts/check-no-cuda.sh` and `scripts/check-clean-brand.sh`.
6. **Update documentation:**
   - Add the new pinned SHA and adaptation rows to [PATCH_LEDGER.md](PATCH_LEDGER.md).
   - Update [MODEL_SUPPORT_MATRIX.md](MODEL_SUPPORT_MATRIX.md) only after real checkpoint validation.
   - Update [../../THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) if any new MIT-licensed source attribution is required.

## Rejection Rules

Reject any upstream change that:

- Introduces a mandatory NVIDIA/CUDA/cuBLAS/TensorRT dependency.
- Relaxes integer overflow checks or file-size validation on untrusted models.
- Changes default network listeners away from loopback-only without explicit user authorization.
- Introduces a license incompatible with All Rights Reserved (Proprietary) redistribution (for example, copyleft terms without explicit approval).
