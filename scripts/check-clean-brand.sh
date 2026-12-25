#!/usr/bin/env bash
set -euo pipefail

# Fails if reference branding leaks into source, UI, configs, or site HTML.
PATTERN='opencode|anomalyco|sst\.dev'

FILES="$(git ls-files \
  | grep -Ev '^(THIRD_PARTY_NOTICES\.md|WEBSITE\.md|docs/|scripts/check-clean-brand\.sh)' \
  | while IFS= read -r f; do [[ -f "$f" ]] && printf '%s\n' "$f"; done || true)"

if [[ -n "$FILES" ]]; then
  HITS="$(printf '%s\n' "$FILES" | xargs -r grep -inE "$PATTERN" || true)"
  if [[ -n "$HITS" ]]; then
    echo "Brand hygiene check failed:"
    echo "$HITS"
    exit 1
  fi
fi

echo "Brand hygiene check passed."
