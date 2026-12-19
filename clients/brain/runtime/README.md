# Freefall Rust brain runtime

This crate is the first Rust-native layer in the incremental brain rewrite. It is separate from the desktop UI and does not modify the Swift/macOS, Windows, or Linux presentation layers.

- **Provider router:** capability-aware asynchronous provider interface, free-tier preference, deterministic priority, and fallback on provider-specific failures. DSH can be added as an adapter once its exact plugin protocol is confirmed.
- **Permissions:** explicit per-capability grants, revocation, and per-action confirmation for higher-impact operations. No capability is granted implicitly.
- **Context pipeline:** pluggable local transforms, accepts only size reductions, stores exact originals before returning recovery handles, and preserves content on transform failure.
- **Output policy:** concise prose and minimal-engineering modes. These policies do not rewrite safety decisions, structured payloads, or command streams.

The current Python brain remains the compatibility implementation. Migrate one subsystem at a time, add parity tests against existing behavior, then switch its call site. Do not remove the Python path until parity and end-to-end tests pass.

Run from `clients/` with `cargo test --locked -p freefall-brain-runtime`.


## Android heuristic evolution (offline simulation)

- `android_sim` runs a seeded, deterministic evolutionary search for exactly 100 generations by default.
- The 60-scenario suite covers 20 Android interaction domains plus 20 explicit fault families: unavailable/intermittent networks, DNS and captive-portal failures, low or read-only storage, memory pressure, thermal throttling, battery saver, app crashes, process death, slow apps, permission denial, unavailable accessibility, obstructing overlays, stale UI, rotation, keyboard failure, background restrictions, and disconnected USB. Fault scenarios use a fault-family holdout split: 15 fault classes are represented in training and 5 complete classes are held out for generalization checks.
- Each domain has independent action weights. A held-out set is kept separate from the training set and reported every generation; the fault split holds out entire fault classes rather than near-duplicate rows.
- Permission-sensitive scenarios apply a hard confirmation penalty outside the learned policy. The optimizer cannot remove or tune this guard.
- This is synthetic training only: it has no Android bridge and cannot inspect a phone, access user data, change settings, grant permissions, or issue input.

Run with `cargo test --locked -p freefall-brain-runtime`. To invoke the experiment from a Rust caller, use `train_android_heuristic_100(seed)`; inspect `EvolutionResult.generations` for per-generation training and holdout scores. No claim of Android-device performance should be made until a separately authorized on-device test suite validates it.


Run the 100-generation experiment and print a CSV-style score trace:

```sh
cargo run --release --locked -p freefall-brain-runtime --bin android-train -- 65249
```

The optional argument is the deterministic seed. This command trains only against the bundled synthetic scenarios; it does not train on a connected phone.
