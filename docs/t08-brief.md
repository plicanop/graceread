# T08 — Durable editions and reading craft

Approved scope based on `main` after `c026d73`. Covers [J03–J05 and J10](../PROJECT.md#the-ten-step-release-journey), F04–F07 and F13. T08 exposes the active edition and beat IDs for T09. Speech and microphone work stay in T09.

## Reading contract

- Extend [Publication](../src/direct/Publication.tsx) and the existing Desk plate. Open the primary edition locally, offer **Earlier editions** and **Read Directly**, and resume each version independently. **Compose again** requires fresh scope disclosure and authorisation through T07. Keep the old edition and its history available through cancellation, failure and successful replacement. Opening, idling, changing models and reopening offline trigger zero inference or regeneration.
- Keep the complete argument in continuous prose. Scrolling either way, keyboard **Previous beat** / **Next beat**, direct jumps and resume select the same deterministic visual state without replay. Keep the relevant source figure or verified SVG in view. Allow keyboard and pointer inspection of nodes and links, with **Reset view**. Isolate each module, retain [SVG image validation](../src/direct/Blueprint.tsx) and use only trusted controls. Fall back to verified text and citations for missing or illegible assets. Never execute generated markup.
- **Show detail** expands prepared claims, relationships and evidence. Keep essential caveats visible, distinguish provenance from claim status and offer **Snooze guidance** / **Restore guidance**. Never invent a derivation, figure region or spoken script absent from the publication.
- **View source** opens the bound original page and highlights the half-open word range. **Back to edition** or Escape restores beat, offset, visual selection, depth and focus without touching Direct position. Report unresolved evidence explicitly. Preserve the quote when geometry is missing.
- Restore after layout settles, reserve figure space and suppress writes during restoration. Coalesce scroll saves, flush on exit and reject stale writes. On failure keep the reader open with **Retry** and explicit **Leave without saving**. Recover the last committed state after interruption.

## Art direction and Direct Reader

Apply [DESIGN.md](../DESIGN.md) through [shared tokens](../src/styles/tokens.css). Tune warm solid Paper against compact frosted tools and solid fallback. Refine the title, prose, math and citation hierarchy, line length and spacing. Frame plates and figures with sharp 1px rules. Keep the Desk quiet with verified artwork, title and started progress only. Reveal metadata and actions on hover or focus. Use full pills, legible contrast, visible focus and non-colour cues. Preserve 150/100 ms reveal/dismiss, zero-bounce capsule, 300–350 ms plate continuity and 120 ms reduced-motion crossfades.

In [Reader](../src/direct/Reader.tsx), add a dismissible **Outline** drawer only for valid [Eligibility.chapters](../src/direct/library.ts). Jump via the existing page guard to `first_page`, mark the current chapter using `page_count`, and return focus on Escape. Group page and zoom controls, show scale and reset, preserve the reading point on zoom and keep Find, Notes and Activity reachable at narrow widths. No permanent sidebar or new extraction.

### T08-D visual grammar

Link prose and visual focus in both directions. Softly ghost unrelated elements while keeping labels readable. Pair explicit status text with solid rules for demonstrated or verified relationships and dashed hairlines for inferred or provisional ones. Verification of a link never upgrades a claim. Caption **Original figure** or **Conceptual reconstruction** and expose node and edge evidence by click and keyboard. One reader state exposes active `edition_id`, `beat_id` and the derived visual snapshot to T09/T10/T12. No blueprint schema change. See the [post-V1 backlog](post-v1-backlog.md).

## Frozen storage and IPC contract

[Schema 4](../src-tauri/src/library/schema_v4_fixture.sql) and [edition reads](../src-tauri/src/library/editions/mod.rs) already support primary-first listing, immutable versions, beats, evidence and topology. Direct `save_position` stores only document page and offset. **Use a transactional 4→5 migration** for mutable `edition_reading_state` keyed by edition with a composite foreign key to `edition_beats(edition,id)`. Store beat-relative offset, bounded visual selections and expansions, guidance preference and a write revision. Missing state opens at the first beat. Keep published rows and Direct history unchanged.

Add typed `get_edition_state` and `save_edition_state` with expected revision. Validate membership, finite offset in [0,1], payload bounds and revision in Rust. Keep [list_editions and get_edition](../src/direct/editions.ts). No new jump command needed for existing evidence. Bind the source to the edition scope, verify page, range and quote against local words, then reuse [SourcePage](../src/direct/SourcePage.tsx) with `read_page` and PDF `render_page` in read-only mode. Page and word data alone cannot guarantee exact figure crops.

Use the [shared DDL](../src-tauri/src/library/edition_reading_state.sql) verbatim for fresh and upgraded stores. [EditionState](../src/direct/editions.ts) uses camelCase. Get takes `editionId`. Save takes `editionId` and `state`, returning the committed snapshot. Default to the first beat, zero offset, no selection or expansions, guidance enabled and revision 0. Compare and increment revision atomically without wrapping. Return `conflict` for stale writes, `missing` for absent editions, `invalid` for bad state and `storage` for persistence failures.

Limit compact serialized state to 16 KiB. Expanded IDs belong to the edition and are unique. Select at most one node or zero-based edge index in the immutable blueprint. Eligible nodes are the union of the beat and its visual. Both edge endpoints must belong to that union. Commands validate before saving and after loading. B tests exercise storage directly with the frozen DDL on v4 until A lands. C tests exercise pure validation.

## Parallel plan

Follow [routing](../ORCA_ROUTING.md). First Codex freezes Rust/TypeScript contracts, module declarations, command registration and permanent failing tests on a common base. Reserve `lib.rs`, `library/editions/mod.rs` and shared harness wiring for the maintainer. Use one worktree per slice. Read-only OpenCode `dispatch` coordinates A–C after paid-agent approval.

| Owner | Exclusive implementation paths and checks |
| --- | --- |
| A · builder-pro | Under `src-tauri/src/library/`, own `schema.sql`, `store.rs`, `tests.rs` using the frozen v4 fixture. Cover fresh install, populated upgrades, rollback, preservation and future-version refusal. |
| B · builder-pro | `src-tauri/src/library/editions/state.rs` and its private tests. Implement reads, atomic saves, conflicts and version isolation against the agreed DDL. Run database integration again with A. |
| C · builder | `src-tauri/src/library/editions/validation.rs` and private tests. Pure state validation against saved blueprint IDs, invalid ranges, malformed payloads and cross-beat selections. |
| Codex · `--effort high` | `src/App.tsx`, `src/direct/**`, `src/styles/**`, `tests/direct-desktop.py`, `tests/direct-flow.js` and `docs/t08-review/**`. Own both readers, Desk, typed client, all styling, keyboard and motion. Update all desktop schema assertions. |

**T11 can run separately with zero file overlap for pure Rust only.** Neither module is wired today. After its own contract and failing tests, assign a separate branch directly to builder-pro for bounded research requests, citation provenance, unavailable results and a pure overlay state model. Limit writes to `src-tauri/src/platform/overlay/**`, `src-tauri/src/retrieval/**` and `src-tauri/tests/t11_foundation.rs`. Use test-only path imports and Cargo test discovery. Cover explicit intake, four states, collapse versus dismissal, denial and no ambient requests. Keep T11 outside T08 dispatch. Defer shared module registration, commands, jobs, manifests, capabilities and live MCP to integration. Codex retains Wayland, portals and overlay UI. No native trials under this plan.

## Acceptance on the integrated tip

1. Run the [build and test commands](../TASKS.md#t01-direct-reading) for fmt, locked strict all-target Clippy, locked Rust tests and npm build. Repeat [offline evaluation](../TASKS.md#t02-evaluation-baseline), T07 fixture discovery and both [desktop runs](t07-review/README.md). Require zero external attempts and ₹0 for offline tests.
2. Automate sustained rapid scroll, beat changes and zero-inference soak checks in `tests/direct-desktop.py` on isolated Arch KDE Wayland. Reserve the uninterrupted 30-minute wall-clock reading pass for the owner at release. Verify reverse and jump equivalence, exact evidence return, delayed assets, resize, zoom, keyboard and reduced motion. Test failed saves, restart offline without a key, two versions with distinct state, unchanged Direct notes and position, and no composition starts on reopen.
3. Review annotated Desk, Direct and Edition captures with the owner. Check legibility and factual fidelity separately on public and held-out material. Record gaps and run the two-stage audit before merge approval. Keep [live checks](../TASKS.md#t07-composition-and-verification) separately opt-in after landing.

## Frozen base results

Formatting, locked strict all-target Clippy and npm build (36 modules) passed. `cargo test --locked` compiled and reported 174 passed, 8 ignored and 18 expected failures. A still opens schema 4 and ignores the schema 5 collision. B and C return `Storage` until implemented. These are the first failing assertions in each test. Later assertions must also pass on integration.

```text
Track A
library::editions::tests::concurrent_starts_and_writers_converge_without_corruption
library::tests::fresh_schema_5_creates_strict_jobs_table_with_constraints
library::tests::interrupted_migration_rolls_back_without_losing_existing_data
library::tests::schema_1_library_migrates_forward_without_losing_sources_or_anchors
library::tests::schema_2_library_migrates_to_5_with_strict_jobs_table
library::tests::schema_3_migrates_to_5_preserving_journal_on_restart
library::tests::schema_4_to_5_preserves_edition_and_direct_position
library::tests::schema_4_to_5_rolls_back_on_ddl_collision
library::tests::versioned_store_refuses_downgrade
Track B
library::editions::tests::contracts::persistence::failed_write_preserves_revision_and_snapshot
library::editions::tests::contracts::persistence::missing_state_defaults_to_first_beat
library::editions::tests::contracts::persistence::stale_revision_cannot_overwrite_committed_state
library::editions::tests::contracts::persistence::versions_and_direct_position_are_independent
Track C
library::editions::tests::contracts::membership::cross_beat_and_ambiguous_selections
library::editions::tests::contracts::membership::invalid_offsets
library::editions::tests::contracts::membership::oversized_payload
library::editions::tests::contracts::membership::unknown_ids
library::editions::tests::contracts::membership::valid_visual_selections_and_endpoints
```
