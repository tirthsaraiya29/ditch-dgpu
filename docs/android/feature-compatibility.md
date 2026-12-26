# Android feature compatibility matrix

Audit basis: updated to reflect implemented source code in `crates/ditch-server`, `engine/`, and `app/` vs pending on-device/checkpoint validation.

| Feature | Existing implementation in repository | Android support | Remaining work |
|---|---|---|---|
| Host discovery | Manual host URL entry; no mDNS advertisement | Manual endpoint entry | Define LAN discovery, host identity verification, and expiry |
| Pairing | `ditchd` OTP pairing (`/v1/pair/start`, `/v1/pair/complete`) and device revocation | Implemented (`HostStore.kt` Keystore AES-GCM) | LAN cleartext blocker (`AND-018`) / TLS identity & rotation |
| Chat streaming | `ditchd` `/v1/sessions/{id}/messages` + SSE (`/v1/events`) and WebSocket (`/v1/ws`) | Implemented (`DitchApiClient.kt`, pending device validation) | Replay cursors, idempotency keys, device testing |
| Model selection | `ditchd` `/v1/models`, `/v1/models/dir`, `/v1/models/select` | Implemented (filter/toggle/select) | Real GGUF checkpoint validation |
| Session history | `ditchd` session CRUD + clear/compact/diff/context | Implemented (drawer with grouping) | Pagination and conflict handling |
| Hardware monitoring | `ditchd` `/v1/telemetry` | Implemented (live telemetry view) | Physical hardware validation |
| Tool execution | `ditchd` `/v1/approvals` and `/v1/approvals/{id}/decide` | Implemented (permission policy & approval flow) | Audit trail hardening and device testing |
| Generation cancellation | `ditchd` `/v1/sessions/{id}/abort` | Implemented | Idempotency/terminal-state testing |
| Authentication | Bearer token auth + CSRF guard middleware | Implemented (Keystore AES-GCM) | TLS certificate lifecycle and hybrid PQ transport |
| Notifications | Client-side notifications & sound cues | Implemented (pending device validation) | Background push/delivery policy |

## Status definitions

- **Implemented:** source code exists in the inspected repository.
- **Tested:** executable tests demonstrate the behavior.
- **Partially implemented:** a working subset exists with explicit boundaries.
- **Blocked by backend:** Android cannot implement the real operation until a host capability and contract exist.
- **Planned:** appears in architecture or roadmap text only.

No host-dependent feature is marked implemented or tested by this audit.
