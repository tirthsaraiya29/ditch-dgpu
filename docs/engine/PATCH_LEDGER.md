# Upstream Patch Ledger

This ledger tracks every upstream `llama.cpp` revision audited and every specific reference, adaptation, or patch brought into `engine/`.

**Upstream URL:** `https://github.com/ggml-org/llama.cpp`
**Strategy:** Option A external reference audit (see [UPSTREAM_AUDIT.md](UPSTREAM_AUDIT.md)).

## Audited Revisions

| Audit ID | Upstream Tag / Commit SHA | Audit Date | Reviewer | Status | Notes |
|---|---|---|---|---|---|
| Pending | `[PINNED_SHA_PENDING_OFFLINE_AUDIT]` | N/A | N/A | Pending | No external upstream clone was performed in the offline environment. Record the pinned 40-char SHA before importing any upstream-derived code. |

## Patch and Adaptation Entries

Record one row per file-level reference or adaptation. Do not record unverified or planned imports as applied.

| Entry ID | Upstream Area / File | Local Target | Disposition | Reason | Test Evidence |
|---|---|---|---|---|---|
| None yet | N/A | `engine/` | N/A | Initial documentation baseline | N/A |

## Rules

1. Cite the exact upstream commit SHA and file path for any adapted MIT-licensed code.
2. Preserve copyright and MIT permission notices in [../../THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md).
3. Record why an upstream change was rejected if it relates to NVIDIA/CUDA, legacy-only architectures, or incompatible licensing.
4. Keep each entry tied to a runnable test or sanitizer check whenever executable code changes.
