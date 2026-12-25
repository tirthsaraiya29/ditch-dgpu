# Engine Security and Parsing

The standalone C/C++ inference engine (`engine/`) processes untrusted local inputs: model weight files, metadata headers, tokenizer definitions, and prompt payloads. This document defines the required security and memory-safety controls.

## Untrusted Model Parsing

Treat every model file, header, metadata key/value table, and tensor descriptor as untrusted input:

- **Format and version checks:** Validate magic bytes, format versions, and required metadata keys before allocating buffers.
- **Checked integer arithmetic:** Use overflow-checked multiplication and addition (`__builtin_mul_overflow` / checked helpers in C/C++) for every tensor element count, byte-size calculation, offset computation, KV-cache sizing, and scratch buffer allocation.
- **Bounds and alignment checks:** Verify every tensor offset and byte range lies strictly within the mapped or opened file size, with required alignment checked before pointer casts or SIMD loads.
- **String and metadata caps:** Enforce hard upper bounds on metadata array counts, string lengths, vocabulary sizes, layer counts, and context lengths to prevent resource exhaustion and integer truncation.
- **Fail closed:** Reject malformed or truncated files cleanly with an explicit error code; never fall through to partial execution or undefined behavior.

## Zero-Leak Memory Discipline

- Own all heap allocations, file descriptors, mappings, and backend handles through deterministic RAII wrappers (C++20) or explicit cleanup paths (C11) on every success and error branch.
- Enforce explicit pre-load memory budgets covering weights, KV cache, activations, and scratch space before allocating large buffers.
- Verify zero leaks and zero undefined behavior under AddressSanitizer (ASan), UndefinedBehaviorSanitizer (UBSan), and LeakSanitizer (LSan) in `.github/workflows/engine-sanitizers.yml`.

## Network Binding and Session Isolation

- **Loopback-only default:** Any engine-facing local service endpoint must bind to loopback (`127.0.0.1` / `::1`) by default. Remote exposure belongs only to authenticated host pairing flows outside the raw inference engine.
- **No direct tool authority:** The engine generates tokens only; tool permissions, filesystem confinement, and approvals remain enforced deterministically by the Rust agent harness.
- **Session isolation:** Separate KV-cache state, sampling RNG state, and scratch buffers per session or request context. Clear sensitive buffers when a session ends or is reset.
- **No silent remote fallback:** Do not transmit prompts, model metadata, or diagnostics over the network from the inference engine.

## Fuzzing and Static Analysis

- Maintain fuzzing targets for untrusted parser entry points (header decoding, metadata key/value parsing, tensor bounds validation, and tokenizer ingestion).
- Run CodeQL C/C++ analysis over `engine/` via `.github/workflows/codeql.yml`.
- Run ASan/UBSan/LSan Linux CI checks via `.github/workflows/engine-sanitizers.yml`.
- Reject regressions introduced during upstream reference audits; see [UPSTREAM_AUDIT.md](UPSTREAM_AUDIT.md).
