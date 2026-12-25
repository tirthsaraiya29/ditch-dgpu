# Ditch dGPU threat model

**Status:** Active threat model covering application contracts and the standalone C++20/C11 inference engine (`engine/`).

## Assets

- Source code and project files accessed by tools.
- Local sessions, task plans, diffs and execution evidence.
- Model/provider credentials and host identity keys.
- Approval decisions and client pairing credentials.
- Build artifacts and user workspace metadata.
- Local model weight files and KV-cache / session memory buffers.

## Trust boundaries

1. User instructions versus model-generated content.
2. Model output versus deterministic tool policy.
3. Project files, repository metadata and web content versus trusted application code.
4. Untrusted local model files (headers, metadata, tensors, tokenizers) versus the C++20/C11 inference engine.
5. Desktop/TUI local processes versus the host service.
6. Android and other remote clients versus the host service.
7. Tool subprocesses versus the user's operating-system account.

## Threats and required controls

| Threat | Required control |
|---|---|
| Prompt injection in repository or web content | Treat retrieved content as untrusted data; policy remains deterministic |
| Model requests unauthorized actions | Typed tool schemas, capability checks and approval gates |
| Path traversal or symlink escape | Handle-relative filesystem confinement; reject symlinks/reparse points where unsupported |
| TOCTOU filesystem races | Avoid check-then-open path flows; use OS handle-relative APIs |
| Malicious subprocess behavior | Least privilege, timeouts, output caps, cancellation and isolation |
| Secret leakage | Secret-aware environment filtering, redaction and no credentials in prompts |
| Unauthorized LAN client | Mutual authentication and per-device authorization |
| Replay of approval or task requests | Nonces/request IDs, expiry and idempotency records |
| Stale or revoked device credentials | Central revocation and short-lived session authorization |
| Corrupt or partial persistence | Atomic writes, schema versions, recovery and integrity checks |
| False task completion | Independent acceptance checks and evidence-backed terminal states |
| Resource exhaustion | Bounded queues, memory limits, timeouts and concurrency budgets |
| Malformed model files / integer overflow | Checked overflow arithmetic, strict bounds/alignment validation, metadata caps and fail-closed loading ([SECURITY_AND_PARSING.md](../engine/SECURITY_AND_PARSING.md)) |
| Engine memory leaks or UB | Zero-leak RAII/cleanup discipline verified by ASan, UBSan and LSan CI workflows |
| Cross-session data leakage in inference | Per-session KV-cache, RNG and scratch buffer isolation with cleanup on reset/close |
| Unintended engine network exposure | Loopback-only (`127.0.0.1` / `::1`) default bind for engine-facing endpoints |

## Security invariants

- A model cannot grant itself permissions.
- An approval is scoped to the exact action it authorizes.
- Denial, expiry and revocation fail closed.
- A task cannot be marked complete based solely on assistant text.
- Remote control is disabled until authenticated pairing is implemented.
- Untrusted model parsing fails closed on overflow, truncation, or out-of-bounds offsets.
- Engine-facing local endpoints bind to loopback only by default.
- No cryptographic algorithm or post-quantum security claim is made until implementation and independent review are complete.

## Scope notes

Engine security and parsing requirements are detailed in [docs/engine/SECURITY_AND_PARSING.md](../engine/SECURITY_AND_PARSING.md). Upstream audit and no-CUDA enforcement are tracked in [docs/engine/UPSTREAM_AUDIT.md](../engine/UPSTREAM_AUDIT.md). Production host sandboxing, fuzz corpus expansion, and independent security review remain ongoing work.
