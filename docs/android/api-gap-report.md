# Android host API gap report

> **Historical note:** The original finding below was written before `ditchd` (`crates/ditch-server/src/routes.rs`) landed. The daemon now implements `/v1/*` routes for health, OTP pairing, devices, sessions, messages, abort/clear/compact/btw/diff/context, models, providers, config, telemetry, approvals, workspace/files/git/terminal, SSE (`/v1/events`), and WebSocket (`/v1/ws`). Remaining gaps relative to this report are TLS certificate lifecycle, mDNS/LAN discovery, pagination, monotonic replay cursors, and hybrid post-quantum transport.

## Finding (historical pre-daemon baseline)

The inspected repository does not contain a host-side API implementation or protocol specification. There are no API route definitions, OpenAPI documents, protobuf schemas, WebSocket event types, authentication handlers or service listener configuration in the main branch tree.

A production Android client cannot safely implement discovery, pairing, chat, sessions, models, telemetry or tool approvals without inventing incompatible endpoints. This report records the contracts that must be designed and implemented before those features can be connected.

## Required contract groups

### 1. Host identity and discovery
- Versioned host descriptor: stable host ID, display name, OS, architecture, software version and advertised capabilities.
- Discovery records are not proof of identity.
- Manual endpoint validation and bounded discovery timeout.
- Explicit host-key/fingerprint verification during pairing.

### 2. Pairing and authorization
- Secure initial pairing with user-visible identity confirmation.
- Client identity and revocable client credential.
- Scoped authorization claims and expiry.
- Credential rotation, client revocation and host reset behavior.
- TLS certificate validation and documented local-network trust model.
- Rate limits and replay protection.

### 3. Session and agent operations
- Create/list/get/rename/archive/delete session operations.
- Stable session and message IDs; idempotency keys for message submission.
- Agent turn lifecycle and explicit generation state.
- Idempotent cancellation.
- Pagination, conflict behavior and session ownership rules.

### 4. Streaming events
- Documented transport choice and protocol version negotiation.
- Typed events for message deltas, tool lifecycle, permission requests, terminal errors and completion.
- Monotonic event IDs, replay/resume cursor and duplicate suppression.
- Explicit terminal state and partial-output semantics.
- Backpressure, heartbeat and reconnect policy.

### 5. Model management
- Model inventory with architecture, parameter metadata, quantization, file size and context limits where known.
- Capability-based backend compatibility, not guessed labels.
- Load/unload/select operations with progress and failure reasons.
- Memory estimate provenance and unavailable values.

### 6. Telemetry
- Host hardware inventory and capability flags.
- Metric values with unit, source timestamp and availability state.
- Distinguish shared memory from dedicated VRAM.
- Sampling interval, stale-data threshold and permission requirements.

### 7. Tool execution and approvals
- Typed tool invocation and execution IDs.
- Sanitized arguments and bounded output references.
- Pending approval request with exact scope, risk class, expiry and host-side policy.
- Approve/deny decision bound to one request ID and one authenticated client.
- Cancellation support declared per tool.
- Append-only audit events.

## Suggested API shape (proposal, not an existing contract)

Use a versioned base path such as `/api/v1` only after the host team accepts it. Define schemas in a shared, language-neutral specification before client implementation.

Potential resource groups: `/host`, `/pairing`, `/sessions`, `/models`, `/telemetry`, `/tools` and `/events`. These are naming suggestions only. No client code in this branch should call them until matching server routes and schemas are merged.

## Blocking decisions

1. Whether the host service is LAN-only or can be exposed remotely.
2. Host TLS identity and certificate lifecycle.
3. Pairing protocol and credential format.
4. WebSocket versus SSE, including replay and event ordering.
5. Agent/session concurrency and multi-client policy.
6. Approval semantics and host-side enforcement.
7. Minimum host version and compatibility negotiation.

## Security requirement

Do not solve missing protocol work by disabling TLS validation, using unauthenticated local endpoints, embedding shared secrets in the APK, or treating mDNS discovery as authentication.
