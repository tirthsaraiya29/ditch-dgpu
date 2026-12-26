#!/usr/bin/env bash
set -euo pipefail

OUT="${1:-engine-benchmarks.json}"
if [[ -n "${DITCH_ENGINE_BUILD:-}" ]]; then
  BUILD_DIR="$DITCH_ENGINE_BUILD"
elif [[ -x "engine/build/ditch-infer" ]]; then
  BUILD_DIR="engine/build"
else
  BUILD_DIR="build-engine"
fi
BIN="$BUILD_DIR/ditch-infer"

if [[ ! -x "$BIN" ]]; then
  echo "ERROR: $BIN not found. Build engine first." >&2
  exit 1
fi

MODEL_FLAG=()
if [[ -n "${DITCH_MODEL_PATH:-}" && -f "${DITCH_MODEL_PATH}" ]]; then
  MODEL_FLAG=(--model "$DITCH_MODEL_PATH")
fi

"$BIN" --bench --json "${MODEL_FLAG[@]}" > "$OUT"
echo "Benchmark report written to $OUT"
