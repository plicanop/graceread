# T07 · Compose and verify

Phase 0 freezes the integration contract from main at `cb3cbf2`. Follow [J01–J04 and F02–F07](../PROJECT.md), [D-005 through D-009 and D-014](../DECISIONS.md), [routing](../ORCA_ROUTING.md) and the [release gates](../TASKS.md#release-gates). Full T11 including browser, overlay and external investigation waits until T07 stabilizes. Preserve T06 offline reading and single-page OCR. No new dependencies planned, system packages, paid calls, live Sarvam requests, push or merge to main. Pause after the base commit before creating worktrees or dispatching.

## Disjoint File Ownership

| Track | Branch | Owner | Exclusive write paths |
| --- | --- | --- | --- |
| A | `feat/t07-composition` | OpenCode builder-pro | `src-tauri/src/jobs/{policy.rs,runner.rs,commands.rs}`, `src-tauri/src/composition/pipeline/**`, `src-tauri/src/sarvam/composition.rs` |
| B | `feat/t07-editions` | OpenCode builder-pro | `src-tauri/src/library/{schema.sql,store.rs,job_store.rs}`, `src-tauri/src/library/editions/**` |
| C | `feat/t07-verification` | OpenCode builder (free) | `src-tauri/src/composition/verification/**`, `src-tauri/src/composition/topology/**`, `tests/evaluation/t07/**` |
| D | `feat/t07-ui` | Codex | `src/App.tsx`, `src/direct/**`, `src/index.css`, `tests/direct-desktop.py`, `tests/direct-flow.js` |

Zero shared write paths. Within D, keep the frozen [job](../src/direct/jobs.ts) and [edition](../src/direct/editions.ts) IPC signatures unchanged. All unlisted files stay frozen, including root module wiring, permanent tests, fixtures and shared fakes. Put new tests inside owned modules. Raise contract changes with the maintainer before editing outside a track. Report results by hash and defer register updates until merge.

## Shared contract

- [Rust types and traits](../src-tauri/src/composition/mod.rs) and [jobs](../src-tauri/src/jobs/mod.rs) define camelCase JSON. Blueprint schemaVersion 1 versions its entire nested graph. A page is one-based and its word range is zero-based, half-open in the immutable IR. Edition scope carries source digest, intention and any chapter bounds. Keep source origin and revision available through that digest. Store provenance separately from claim status.
- A calls `pipeline::scoped_pages` with the resolved scope and reads `DocumentCatalog::source_page` only in range. Inject `CompositionTransport`, `EditionStore`, `BlueprintVerifier` and `TopologyRenderer`. Production uses B's SqliteJobStore and C's verification::Verifier and topology::Renderer. Phase 0 stubs reject work. [MemoryJobStore](../src-tauri/src/jobs/test_support.rs) implements both stores. [ScriptedTransport, FakeVerifier and FakeRenderer](../src-tauri/src/composition/test_support.rs) are test-only.
- A and B use job version compare-and-swap. Queued → Sending before the first external pass. On success save_checkpoint commits the structured draft and progress, increments job version and returns Fetching. Only composition may transition Fetching → Sending for the next authorized pass. Each checkpoint carries a monotonically increasing progress version per job. Mark interrupted sends uncertain. Never replay ambiguous paid work or resume automatically on open. Refuse stale completion after cancellation.
- Emit `composition_progress` after commit and retain `job_changed` for lifecycle. Progress snapshots replace earlier versions for the same job. Subscribe before reading get_composition_progress and discard stale or unrelated arrivals. list_editions returns latest primary first. get_edition returns an immutable edition or null. Missing progress is null. Local reads require no key and never invoke a model. Use existing safe JobError codes across IPC.

## Acceptance by track

**A · Authority and execution.** Enable only eligible composeFull and composeChapter alongside test and OCR. Validate bounded optional intention, bind it and the resolved scope to a window-bound single-use preview_action grant, then accept only grantId at start_job. Reject stale, forged, deferred, overlapping, unreadable or over-budget targets before transport. Never silently add OCR. Cap the plan at six passes in order of structure, dependencies, evidence, visuals, narrative and verification. Bound inputs, output, time and credits exposure. Implement Rust Sarvam 105B transport with a stable prompt-prefix caching hook scoped to authorized material. Record no cache savings without evidence. Inspect all fake outbound bodies including prefixes for adjacent sentinels. Exercise cancellation, crash recovery, key failure, throttling, offline and ambiguous sends. Close both T06 cases with separate-process simultaneous starts and credential replacement during an in-flight status read. Coordinate storage guarantees with B.

**B · Durability.** Implement transactional SQLite 3→4 with fresh and 1/2/3 upgrade parity. Preserve older sources, notes, positions, OCR constraints and jobs. Refuse newer schemas. Test injected failure, rollback and restart. Journal both actions, bounded checkpoints and exclusive active targets across processes. Persist immutable versions, precise evidence, structured beats and assets. Publish only verified, scope-matched data. Atomically commit version, primary selection and completion, clearing the checkpoint. Test stale versions, competing writers, interruption, duplicate IDs and deliberate revisions. Keep earlier editions readable offline. No grants, credentials, raw prompts or provider payloads in the journal.

**C · Verification and artwork.** Strictly decode bounded versioned data. Reject duplicate IDs, dangling references, executable content, invalid ranges, fabricated quotes, semantically unsupported claims and unjustified certainty. A matching quotation alone is insufficient. Preserve cycles, direction, labels and uncertainty. Generate deterministic SVG from trusted primitives only, escaping labels and excluding external resources. Check accuracy and legibility separately. Prefer clear source figures, then simpler verified views or text. Run deterministic offline fixtures for Bitcoin, LocateAnything v2, LIGO, Robust Circadian Clocks, Navier–Stokes and Olah plus unfamiliar and adversarial inputs. No benchmark recognition. Record regressions, unsupported cases and D-014 comparison limits. Live quality, timing, price and routing decisions remain open.

**D · Desk and publication.** Follow [DESIGN.md](../DESIGN.md) and [tokens](../src/styles/tokens.css). Offer “Read Directly”, optional “What would you like to understand?” and “Compose Edition”. Show the exact work or selected chapter and “Sarvam may use credits” before confirmation. Keep direct reading available on refusal or failure. Show actual external activity, cancellation and honest recovery. Increment SVG strokes only on real discoveries. Label provisional links, reserve finished plate art for verified topology and keep uncomposed plates typographic. Never inject provider markup. Preserve the zero-click argument with reversible beats and evidence jumps. Reopen locally without recomposing. Verify focus, keyboard, hover parity, 120 ms reduced-motion crossfades and offline desktop flows. Update the schema assertion to 4 for integration.

## Phase 0 verification

Run `cargo fmt --check` and `cargo test --locked` inside src-tauri. From root run `cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings` and `npm run build`. Formatting, lint and build must pass on every branch. Each track turns its own tests green and reports remaining base failures. Require all active tests green on integration, offline evaluation, isolated Arch KDE Wayland desktop evidence and independent audit before the merge decision. Preserve ignored live gates until separately authorized.

Observed on the frozen base from cb3cbf2, 2026-12-29. Formatting, strict Clippy and build passed. Rust compiled with 123 passed, 15 failed and 8 ignored. Both preview_and_local_paths_make_zero_provider_calls and direct_reading_and_reopening_enqueue_no_ai_jobs passed. No desktop or live verification in Phase 0.

### Observed failing tests

C returns Schema for valid and invalid candidates until the verifier exists. A returns InvalidScope for both previews and scoped input. B leaves user_version at 3 on six paths and rejects the composition journal insert as InvalidScope. The publication test stops there, before the rollback and immutable replay assertions. These are contract failures after compilation.

```text
composition::tests::accepts_supported_blueprint_and_rejects_unknown_fields
composition::tests::rejects_contradiction_even_with_exact_quote
composition::tests::rejects_dangling_edge
composition::tests::rejects_executable_prose
composition::tests::rejects_fabricated_quote
jobs::contract_tests::chapter_input_excludes_adjacent_sentinels
jobs::contract_tests::chapter_scope_resolves_only_stored_range_and_excludes_adjacent_sentinels
jobs::contract_tests::full_composition_grant_binds_intention
library::tests::fresh_schema_4_creates_strict_jobs_table_with_constraints
library::tests::interrupted_migration_rolls_back_without_losing_existing_data
library::tests::publication_is_atomic_immutable_and_reopenable
library::tests::schema_1_library_migrates_forward_without_losing_sources_or_anchors
library::tests::schema_2_library_migrates_to_4_with_strict_jobs_table
library::tests::schema_3_migrates_to_4_preserving_journal_on_restart
library::tests::versioned_store_refuses_downgrade
```
