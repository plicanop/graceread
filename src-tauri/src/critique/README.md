# T10 sketch critique foundation

This branch-local module implements the pure-Rust contracts behind T10's
three-state stage switcher. It is intentionally isolated from Tauri, SQLite,
the composition store and all provider code; it performs zero network, AI,
filesystem or OS calls and adds no dependencies.

## Contracts

- `UserSketchModel` (`model.rs`): schema version 1, bounded JSON payload
  (512 KiB), at most 128 nodes and 512 directed edges, stable unique IDs,
  normalized labels, optional aliases, optional per-item confidence and note.
  Decoding rejects unknown fields, duplicate IDs, dangling edges and over-limit
  values.
- `BlueprintReferenceProjection` (`blueprint.rs`): read-only snapshot of the
  active edition beat's verified blueprint. Every node and edge carries
  epistemic status and at least one source anchor reference. Cycles are valid.
- `CritiqueOverlay` and `CleanReconstruction` (`diff.rs`): deterministic
  comparison of a sketch against the projection. Every blueprint and sketch
  node/edge is classified exactly once:
  - `Aligned`
  - `ReversedDependency`
  - `MissingCoreConcept` / `MissingLink`
  - `UnsupportedAddition`
  - `EpistemicMismatch` (sketch confidence `Certain` against a hedged source
    status: `Inference`, `Interpretation`, `Hypothesis` or `Uncertain`)

## Matching rules

Labels and explicit aliases are normalized by lowercasing, keeping Unicode
alphanumerics and collapsing all other characters to single spaces. Node
matching is one-to-one and conservative: ambiguous alias matches are not
forced. Edge matching requires mapped endpoints, matching direction (or the
reverse for `ReversedDependency`) and equivalent normalized/aliased labels.
Parallel and cyclic edges are preserved in blueprint order.

## Clean reconstruction

`CleanReconstruction` is built from the verified blueprint baseline. It keeps
all blueprint nodes, directed edges and cycles, attaches source-anchor pins and
corrections for resolved differences, and records unsupported sketch additions
separately with `included_in_reconstruction = false`. It never mutates the
published edition or the projection input.

## Deferrals and limits

- No photo/speech extraction, layout reconstruction, rendering, SQLite
  persistence, Kept serialization or IPC wiring is in this slice; later T10
  work owns those integrations.
- Alias resolution is explicit and conservative. Semantic synonyms require
  aliases supplied by extraction or the verified blueprint; the engine does not
  invent them.
- `Asserted` is treated as a stated author claim rather than a hedged source
  status; only `Inference`, `Interpretation`, `Hypothesis` and `Uncertain` are
  considered hedged for epistemic-mismatch detection.
- The module is compiled by `src-tauri/tests/t10_foundation.rs` through
  `#[path = "../src/critique/mod.rs"]`; root module wiring remains untouched
  until integration.
