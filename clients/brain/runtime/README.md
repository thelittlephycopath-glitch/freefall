# Freefall Rust brain runtime

This crate is the Rust-native foundation for Freefall's offline-first intelligence runtime. The Android controller, planner, local knowledge store, tokenizer, and model kernels are being built as independent Rust modules. The existing Python brain remains a compatibility path during migration; the UI is unchanged.

## Design rules

- **No DSH and no required cloud model.** The primary inference path is a locally stored model. Optional online capabilities, if ever added, must be opt-in and cannot be required for core operation.
- **Rust-native core.** Tokenization, quantized tensor kernels, retrieval, task planning, permissions, and Android action orchestration are implemented in Rust. No third-party neural-network runtime is required.
- **4-bit model target.** The model will use packed signed INT4 weights with per-group or per-row scales. The current quantized module is a tested matrix primitive, not yet a complete transformer or trained language model.
- **Small model, external knowledge.** The model handles language, reasoning, conversation, and planning. A local notebook and search index supply facts and procedures so the model does not need to memorize every technical topic.
- **Linked notebook memory.** Notes have stable IDs, tags, and graph links. Retrieval uses a deterministic inverted index and bounded graph expansion; ordinary exact-term lookup does not invoke the language model.
- **Task decomposition.** The model proposes structured steps; Rust validates dependency graphs and tracks readiness/completion. The planner does not silently execute sensitive actions.
- **Independent safety boundary.** Permission grants, per-action confirmation, and deny rules remain deterministic and outside model weights. Learned policies cannot weaken them.
- **Evidence first.** Simulator results are not device results. Model size, RAM, latency, battery, retrieval quality, and task success must be measured on supported Android devices before performance claims.

## Current Rust primitives

- tokenizer: byte-fallback tokenizer with greedy vocabulary tokens and round-trip tests.
- quantized: packed signed INT4 matrix storage and a dependency-free matrix-vector kernel.
- memory: local inverted-index search and bounded linked-note traversal.
- planner: validated task DAGs, dependency gating, and completion tracking.
- permissions: explicit least-privilege grants and per-action confirmation.
- android_sim: deterministic Android interaction and fault simulation.
- INSTRUCTIONS.md: versioned local-agent operating instructions; deterministic Rust safety gates always override model text.

## Still to build

1. Trainable small transformer: embeddings, attention, normalization, feed-forward layers, KV cache, sampling, and streaming decode.
2. Rust training pipeline: dataset validation, batching, loss, gradients, optimizer, checkpointing, and reproducible evaluation.
3. Tokenizer vocabulary trainer and versioned model bundle format.
4. Durable notebook pack format: deduplicated strings, compressed payloads, checksums, atomic writes, and migrations.
5. Hybrid retrieval: exact inverted index, prefix/fuzzy lookup, phrase matching, and graph expansion.
6. Model-guided planner that emits a typed plan, asks when uncertain, and verifies each step's result.
7. Android on-device bridge, followed by emulator and real-device fault testing with explicit permissions.

Run from clients/ with: cargo test --locked -p freefall-brain-runtime
