#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PATTERN='api\.openai\.com|api\.anthropic\.com|openrouter\.ai|11434/v1'
TARGETS=(
  "$ROOT_DIR/crates"
  "$ROOT_DIR/apps/ditch-cli"
  "$ROOT_DIR/apps/ditch-desktop/src"
  "$ROOT_DIR/apps/ditch-desktop/ui/src"
  "$ROOT_DIR/app/src"
)

existing=()
for target in "${TARGETS[@]}"; do
  if [[ -e "$target" ]]; then
    existing+=("$target")
  fi
done

if [[ ${#existing[@]} -eq 0 ]]; then
  exit 0
fi

if grep -rnE "$PATTERN" "${existing[@]}"; then
  echo "ERROR: External API endpoint reference found. Inference must stay on built-in ditch-engine." >&2
  exit 1
fi
