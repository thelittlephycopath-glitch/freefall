# Freefall Rust brain runtime

This crate is the Rust-native foundation for Freefall's offline-first intelligence runtime. The Android controller, planner, local knowledge store, tokenizer, search orchestration and model kernels are being built as independent Rust modules. The existing Python brain and platform speech adapters remain compatibility paths during migration; the UI is unchanged.

## Design rules

- **No DSH and no required cloud model.** The primary inference path is a locally stored model. Online web search is a separate, opt-in capability and requires a configured search backend.
- **Rust-native core.** Tokenization, quantized tensor kernels, retrieval, task planning, permissions, Android action policy, search fan-out and voice policy are implemented in Rust. No third-party neural-network runtime is required.
- **4-bit model target.** The model will use packed signed INT4 weights with per-group or per-row scales. The current quantized module is a tested matrix primitive, not yet a complete transformer or trained language model.
- **Fast parallel search.** The search coordinator caps each request at four distinct queries and polls provider futures concurrently. The provider adapter still needs to connect to a real online web-search service and enforce network timeouts.
- **Voice and personality.** The voice policy accepts platform ASR transcripts, supports Butler, Concise, Analytical, Alert and Quiet modes, and emits style directives for the local model. Audio capture, speech recognition and speech synthesis remain platform adapters; the UI is unchanged.
- **Proactive alerts.** Alerts are opt-in and off by default. The policy only speaks generic high-priority notification metadata; message bodies and follow-up actions remain behind privacy and permission checks.
- **Linked notebook memory.** Notes have stable IDs, tags, and graph links. Retrieval uses a deterministic inverted index and bounded graph expansion.
- **Independent safety boundary.** Permission grants, per-action confirmation, and deny rules remain deterministic and outside model weights. Learned policies cannot weaken them.
- **Evidence first.** Simulator results are not device results. Model size, RAM, latency, battery, retrieval quality, and task success must be measured on supported Android devices before performance claims.

## Current Rust primitives

- tokenizer: byte-fallback tokenizer with greedy vocabulary tokens and round-trip tests.
- quantized: packed signed INT4 matrix storage and a dependency-free matrix-vector kernel.
- memory: local inverted-index search and bounded linked-note traversal.
- planner: validated task DAGs, dependency gating, and completion tracking.
- permissions: explicit least-privilege grants and per-action confirmation.
- android_sim: deterministic Android interaction and fault simulation with an evolved-policy runtime adapter.
- search: dependency-free asynchronous fan-out of up to four online query futures, deduplication and relevance/freshness ranking.
- voice: transcript confidence handling, selectable speaking modes, butler-style persona directives and opt-in proactive alert policy.
- INSTRUCTIONS.md: versioned local-agent operating instructions; deterministic Rust safety gates always override model text.

## Still to build

1. Trainable small transformer: embeddings, attention, normalization, feed-forward layers, KV cache, sampling, and streaming decode.
2. Rust training pipeline: dataset validation, batching, loss, gradients, optimizer, checkpointing, and reproducible evaluation.
3. Tokenizer vocabulary trainer and versioned model bundle format.
4. Durable notebook pack format: deduplicated strings, compressed payloads, checksums, atomic writes, and migrations.
5. A concrete fast online web-search backend with real provider timeouts, cancellation, and end-to-end latency benchmarks.
6. Platform ASR/TTS bridge and Android notification-listener integration with explicit per-source opt-in and lock-screen privacy enforcement.
7. Model-guided planner that emits a typed plan, asks when uncertain, and verifies each step's result.
8. Android on-device bridge, followed by emulator and real-device fault testing with explicit permissions.

Run from clients/ with: cargo test --locked -p freefall-brain-runtime
