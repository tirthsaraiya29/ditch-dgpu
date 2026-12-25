# Ditch dGPU client protocol contract

**Status:** Initial domain contract; not a deployed network protocol.

## Compatibility

The shared Rust domain currently defines protocol major version 1, minor version 0. A major mismatch is incompatible. A client must reject a peer minor version newer than the minor version it understands until compatibility rules are explicitly defined.

Every request envelope carries:
- protocol major and minor versions;
- a unique request identifier;
- a typed payload.

Transport authentication, encryption, framing, discovery and replay protection are not implemented by this document or by the envelope type.

## Initial client requests

- `ping`
- `list_sessions`
- `get_session`
- `create_task`
- `cancel_task`
- `decide_approval`

## Initial host events

- `pong`
- `task_updated`
- `approval_requested`
- `diagnostic`

The wire schema must evolve additively within a minor version. Removing or changing the meaning of an existing field requires a major version change. Unknown event variants must be handled as unsupported data rather than causing silent success.

## Security requirements before network deployment

1. Authenticate the host before accepting task or session data.
2. Authenticate and authorize each paired client.
3. Bind approvals to a specific task, tool, arguments digest and expiry.
4. Make cancellation and approval decisions idempotent.
5. Reject replayed or expired authorization material.
6. Never expose an unauthenticated LAN control endpoint.
7. Redact credentials and sensitive tool output from diagnostics.
8. Define explicit revocation and recovery semantics.
9. Publish cross-platform serialization and cryptographic interoperability vectors.
10. Have the cryptographic protocol independently reviewed before claiming post-quantum security.

## Deliberate non-claims

This contract does not implement a host daemon, network listener, LAN discovery, secure pairing, TLS configuration, cryptographic key establishment or Android remote control. Those require a matching host/runtime implementation and integration tests.
