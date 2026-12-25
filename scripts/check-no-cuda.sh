#!/usr/bin/env bash
set -euo pipefail

# Fails if NVIDIA GPU backend code, build flags, or dependencies appear in engine/.
PATTERN='\b(cuda|cublas|cudnn|tensorrt|nvcc|nccl|nvinfer|USE_CUDA|GGML_CUDA)\b'

TARGETS=()
[[ -d engine ]] && TARGETS+=(engine)
[[ -f .github/workflows/engine.yml ]] && TARGETS+=(.github/workflows/engine.yml)
[[ -f .github/workflows/engine-sanitizers.yml ]] && TARGETS+=(.github/workflows/engine-sanitizers.yml)

if [[ ${#TARGETS[@]} -eq 0 ]]; then
  echo "No-CUDA check passed (engine/ not present)."
  exit 0
fi

HITS="$(grep -rnIE "$PATTERN" "${TARGETS[@]}" \
  --exclude-dir=build --exclude-dir=build-* \
  | grep -vE 'no-cuda|no_cuda|No CUDA|NO CUDA|rejects cuda|zero CUDA|cuda_rejected|forbidden|not supported|excluded|non-NVIDIA|check-no-cuda|if\(DEFINED DITCH_CUDA' \
  || true)"

if [[ -n "$HITS" ]]; then
  echo "No-CUDA policy check failed:"
  echo "$HITS"
  exit 1
fi

echo "No-CUDA policy check passed."
