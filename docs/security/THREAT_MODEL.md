# Ditch dGPU threat model

**Status:** Initial threat model for the application and client contracts.

## Assets

- Source code and project files accessed by tools.
- Local sessions, task plans, diffs and execution evidence.
- Model/provider credentials and host identity keys.
- Approval decisions and client pairing credentials.
- Build artifacts and user workspace metadata.

## Trust boundaries

1. User instructions versus model-generated content.
2. Model output versus deterministic tool policy.
3. Project files, repository metadata and web content versus trusted application code.
4. Desktop/TUI local processes versus the host service.
5. Android and other remote clients versus the host service.
6. Tool subprocesses versus the user's operating-system account.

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

## Security invariants

- A model cannot grant itself permissions.
- An approval is scoped to the exact action it authorizes.
- Denial, expiry and revocation fail closed.
- A task cannot be marked complete based solely on assistant text.
- Remote control is disabled until authenticated pairing is implemented.
- No cryptographic algorithm or post-quantum security claim is made until implementation and independent review are complete.

## Out of scope for this client-only workstream

The production host service, cryptographic handshake, sandbox supervisor and inference engine are not implemented by this threat-model document.
