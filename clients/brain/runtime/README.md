# Freefall Rust brain runtime

This crate is the first Rust-native layer in the incremental brain rewrite. It is separate from the desktop UI and does not modify the Swift/macOS, Windows, or Linux presentation layers.

- **Provider router:** capability-aware asynchronous provider interface, free-tier preference, deterministic priority, and fallback on provider-specific failures. DSH can be added as an adapter once its exact plugin protocol is confirmed.
- **Permissions:** explicit per-capability grants, revocation, and per-action confirmation for higher-impact operations. No capability is granted implicitly.
- **Context pipeline:** pluggable local transforms, accepts only size reductions, stores exact originals before returning recovery handles, and preserves content on transform failure.
- **Output policy:** concise prose and minimal-engineering modes. These policies do not rewrite safety decisions, structured payloads, or command streams.

The current Python brain remains the compatibility implementation. Migrate one subsystem at a time, add parity tests against existing behavior, then switch its call site. Do not remove the Python path until parity and end-to-end tests pass.

Run from `clients/` with `cargo test --locked -p freefall-brain-runtime`.
