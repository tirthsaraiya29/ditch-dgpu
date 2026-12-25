# Android feature compatibility matrix

Audit basis: the complete recursive Git tree of `main`, repository README, website implementation notes and the README's current-status checklist. The inspected `main` tree contains project documentation and static website assets only; it contains no Rust runtime, inference engine, agent service, API definitions, protocol schemas, Android source, test suite or release workflow.

| Feature | Existing implementation in repository | Android support on `app` | Required backend work |
|---|---|---|---|
| Host discovery | Not present; no service advertisement or discovery protocol | Not implemented | Define LAN discovery, host identity, expiry and manual endpoint validation |
| Pairing | Security principles documented; no handshake or credential implementation | Not implemented | Define authenticated pairing, identity confirmation, client credentials, revocation and recovery |
| Chat streaming | Agent/model streaming described as planned; no runtime or transport | UI shell only; sending disabled | Implement agent request API and authenticated, resumable event stream |
| Model selection | Custom inference engine is a design target; no model inventory API | Unavailable state only | Implement host model catalog, compatibility metadata and load state API |
| Session history | Persistent agent task/session state is planned; no implementation | Empty state only | Implement session CRUD, pagination, ownership and synchronization |
| Hardware monitoring | Resource metrics are benchmark/telemetry goals; no collector | Unavailable state only | Implement host telemetry collector, capability flags, timestamps and units |
| Tool execution | Tool permissions and execution are design requirements only | Not implemented | Implement typed tool events, audit trail, cancellation contract and approval policy |
| Generation cancellation | Cancellation is a planned harness capability; no API | Not implemented | Add idempotent cancellation and terminal-state events |
| Authentication | High-level security principles only; no concrete trust architecture | Not implemented | Define threat model, host identity, client identity, token lifecycle and TLS policy |
| Notifications | Mobile notifications are planned | Not implemented | Define event subscription, notification policy and background delivery constraints |

## Status definitions

- **Implemented:** source code exists in the inspected repository.
- **Tested:** executable tests demonstrate the behavior.
- **Partially implemented:** a working subset exists with explicit boundaries.
- **Blocked by backend:** Android cannot implement the real operation until a host capability and contract exist.
- **Planned:** appears in architecture or roadmap text only.

No host-dependent feature is marked implemented or tested by this audit.
