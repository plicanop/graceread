# T06 — Enforce permission and job boundaries

Proposal for docs/t06-brief.md against main 8a0b635 · 28 December 2026
TASKS.md T06 · PROJECT.md F02–F03 · D-002 through D-005, D-014, D-017 · ORCA_ROUTING.md

## Definition of done

1. First launch and all direct paths including import, preflight, search, notes, idle, navigation, restart and recovery listing work without setup. Observe zero provider calls and credits with missing and populated keys. No automatic polling on open. Keep live URL retrieval in T11.
2. Settings and invited OCR offer the masked native prompt and OS keyring service com.graceread.app, account sarvam. Test missing, locked/unavailable, malformed, invalid, cancelled, replaced and removed credentials. Cancel preserves the old entry. Verify writes and deletion, surface failures and keep local reading available. Save locally without inference. “Key saved · untested” distinguishes presence from verification. A separate “Test connection · may use credits” sends only the fixed synthetic prompt. No plaintext fallback, key in React, fixture, diagnostics or Git.
3. Rust alone resolves authority from immutable IDs and local IR. Only a deliberate action after disclosure can dispatch. Deny unknown fields/actions, stale or replayed grants, duplicate clicks and mismatched windows, documents, versions or pages. Recheck eligibility and credential state before dispatch. Invalidate outstanding grants on key changes, cancellation or window teardown. Stop further requests under an old key. No ambient or legacy command bypass.
4. OCR initially retains the existing single sparse PDF page flow. Show “Only page N goes to Sarvam Vision. Uses API credits.” Send only its locally rendered image, never the source PDF. Reject non-PDF, out-of-bounds, readable and already transcribed pages before network. Validate image type and 6 MiB limit, bounded response and decompression, document/page cardinality, reading order and usable text. Treat partial, empty, malformed or oversized output as incomplete. Preserve original words, quotes, notes, position and any committed transcription. Search the successful transcription separately.
5. Exercise future scopes offline. Full composition requires full eligibility. For chapters accept only a stored chapter index under chapters triage. Resolve first_page and page_count in Rust with checked bounds. Recheck chapter readability, separability and reasoning budget. Reject missing/deferred eligibility or unsafe ranges. Assert adjacent sentinel text never reaches serialization. Questions get the selected validated anchor only by default, captures only supplied data. Narration and thinking require their own relevant beat/session. Investigation requires a separate explicit request. Reject unsupported actions at IPC. No live composition, speech, capture or research in T06.
6. Show external activity from Rust state in Settings, Reader and Desk, including cancellation, errors and recovery. Keep navigation usable while waiting. Bind results to document and page, refresh via read_page and ignore stale UI updates. Use DESIGN.md and shared tokens, solid fallback, labelled controls, visible keyboard focus, status/alert announcements and reduced motion. Review annotated screenshots with owner after each visual slice.
7. Prove cancellation before and after dispatch, restart at each durable transition, concurrent starts, failed SQLite writes, timeout, lost acknowledgement, permission denial, billing failure, 429, server errors and network loss. No silent paid replay. Diagnostics are local allowlisted event codes, stage, counts, timing and error classes. Exclude content, paths, provider identifiers, payloads, images, headers and secrets. Do not promise remote cancellation or deletion.

## Existing boundaries to change

- src-tauri/src/sarvam/mod.rs currently calls chat::validate on connect. chat.rs sends “Reply OK” with a four-token output cap. Separate local save from explicit test. Retain credentials.rs, prompt.rs and the HTTPS-only, no-redirect client policy.
- src-tauri/src/lib.rs still registers legacy chat, translation, memory and voice commands. Remove unneeded provider entry points from V1 registration or fail closed behind the same Rust policy. Retain reusable modules. Guard the connection test too.
- library/mod.rs checks require_scan. sarvam/scan.rs submits and polls with an in-memory job ID. Split submit, status and results. Keep IDs inside Rust. Bound all reads including error bodies. Disable transport retries for submissions. library/store.rs currently commits transcription separately.
- src/direct/Desk.tsx has accessibility settings only. Scan.tsx chains connect and extract. Reader.tsx gates navigation on processing. Update these plus SourcePage.tsx, library.ts and shared App state. Extend tests/direct-desktop.py beyond its schema-2 assertion and extract_page guard. Preserve existing direct-flow regressions.

## Proposed IPC

Use camelCase Tauri arguments, strict tagged payloads, opaque string IDs and safe typed errors for new operations. Preserve direct reading commands. Retire extract_page and the standalone unguarded sarvam_test entry point in the same change as their callers.

| Command | Result and authority |
| --- | --- |
| sarvam_status(), sarvam_connect(), sarvam_disconnect() | Retain boolean presence, boolean saved/cancelled and void respectively. Local only. Locked store rejects with a safe error. |
| preview_action({request}) | request is {kind:"test"} or {kind:"ocr",documentId,page}. Return {grantId,scope,provider:"Sarvam",mayCost:true}. Scope echoes Rust-resolved kind and exact target. No outbound calls. |
| start_job({grantId}) | Consume a short-lived, in-memory, window-bound grant exactly once after confirmation. Return Job immediately. Never accept a payload, URL, prompt, model or provider ID here. |
| list_jobs() | Local Job[] on mount and after reconnect. Rust emits job_changed with Job. Reconcile by id and monotonically increasing version. |
| cancel_job({jobId}), resume_job({jobId}) | Return Job. Resume only a validated existing remote OCR ID by explicit status/results retrieval. A fresh submission always requires preview and confirmation. |

Job = {id,scope,state,version,externalActive,errorCode}. Scope is the request union above. State is queued, sending, submitted, fetching, completed, failed, cancelled or uncertain. errorCode is nullable and restricted to missingKey, keyring, invalidKey, denied, credits, rateLimited, offline, timeout, incomplete, invalidScope, busy, storage or unknownOutcome. No transcript in events. Use a private Rust authorized-request type and injectable transport, key store and job store for deterministic tests. A grant prevents stale reuse. It cannot establish human intent in a compromised webview. Keep source content inert and the command allowlist narrow.

## SQLite and recovery

Propose schema 2→3 for a durable journal. Schema 2 contains documents, pages and notes only. Keep IR and existing tables intact. Create STRICT jobs with id TEXT primary key, kind, nullable document/page composite FK to pages, state, version, nullable provider_job_id, safe error_code and created/updated timestamps. Constrain kind, target and states. Test jobs have no document or page. Enforce one active OCR per target by partial unique index. Keep grants, keys, images, prompts and responses out of the journal. Keep externalActive transient. Use the same DDL for fresh installs and transactional upgrades. Verify populated 1→2→3, 2→3, fresh 3, interrupted rollback, reopen and newer-version refusal.

- Commit queued before work and sending before any POST. Fail closed if journaling fails. On restart abandon unsent queued work and require new confirmation. Sending without a durable acknowledgement becomes uncertain, including a lost response or failed acknowledgement write.
- Commit provider ID before polling. Restart leaves submitted/fetching dormant until “Check existing job”. Never convert a failed lookup into POST. For tests with no remote handle an interrupted send is uncertain.
- Commit validated pages.transcription and completed state in one transaction guarded by current version and target. On local failure retain the prior checkpoint. Bound polling with cancellation and timeout. Stop late writes after cancellation. If already sent, disclose possible charges and retain any known handle for reconciliation. Unknown outcomes show “May already have been charged” before any separately confirmed new attempt. No automatic retries on key change, restart or network recovery.

## Verification and spend

- Before paid work, enumerate numbered decision cases for policy, credential transitions, job recovery and parsing. Require deterministic offline unit coverage of at least 90% of that matrix and 100% of permission, replay and integrity invariants. Report numerator, denominator and gaps. This is scenario coverage. Report line or branch coverage separately if measured. Test doubles stay test-only.
- Run cargo fmt --check, cargo clippy --locked --all-targets -- -D warnings and cargo test --locked in src-tauri. From root run npm run build, python3 -m unittest discover -s tests/evaluation -v, python3 tests/evaluation/run.py, python3 tests/direct-desktop.py --headquarters and python3 tests/direct-desktop.py. Require all baseline fixtures, zero external attempts on direct paths, isolated native credential checks and real Arch KDE Wayland cancellation/restart checks. Test-only transport must record exact outbound counts and scope. Keep paid tests ignored by default.
- Friend key ₹1,000 total across the sprint. Respect ₹350–450 product and ₹200–350 engineering envelopes. Leave the owner's separate ₹119 reserve untouched. Reconcile prior spend before requesting any allocation. Record estimate, approved ceiling, actual debit, request count and remaining allocation by category. Stop on unknown costs or before exceeding approval. No live call or paid worker is authorised by this brief.
- Proposed T06 live ceiling ₹20 inside product, subject to verified current rates and separate approval. Prepare one public or consented 2–5 page scan slice locally. Send just one chosen sparse page in one OCR submission and perform one explicit synthetic connection test. Bound status/results reads. Reuse the acknowledged job for recovery if possible. No full paper or automatic rerun. Record sanitised stage results and unresolved live gaps. Cache versioned static prompt prefixes where supported, never private inputs. Estimate at uncached rates. No T06 speech. T09 uses Bulbul v4 Flash, excludes v3 and closes idle Dictate sockets immediately.
- Require separate approval for paid engineering with estimate and ceiling, system packages, portal/browser/blur/hardware trials, merge and release. No push.

## Proposed worktrees after approval

Codex owns the common integration base, typed seams, permanent tests observed failing for the intended reasons, module declarations, lib.rs, library/mod.rs, sarvam/mod.rs, frontend, desktop harness and final review. Freeze shared signatures before fan-out. No worker edits shared manifests, registers or another track.

| Branch and distinct sibling directory | Role | Exclusive ownership under src-tauri/src |
| --- | --- | --- |
| feat/t06-job-store · ../graceread-t06-store | builder-pro | library/schema.sql, library/store.rs, library/job_store.rs and storage tests in library/tests.rs. Migrations, atomic claims, transitions and transcription commit. |
| feat/t06-authority · ../graceread-t06-authority | builder-pro | jobs/policy.rs, jobs/runner.rs, sarvam/scan.rs, sarvam/client.rs and inline tests. Grants, scoped payloads, transport, cancellation and reconciliation. |
| test/t06-scope-fixtures · ../graceread-t06-fixtures | builder | jobs/contract_tests.rs only. Offline adversarial fixtures against frozen traits, chapter sentinels, fault sequences, redaction and request counts. |

Read-only dispatch verifies paths and delegates only after budget approval. Stop if isolation fails. Checkpoint on throttling or two failed attempts on one blocker. Require final idle eight-line reports and verify Git. Integrate storage, authority and fixture commits, run all gates on the exact tip, require independent auditor itemized PASS with file and line references for each candidate, then Codex review and owner pre-merge approval. Recheck changed tips. Keep live gaps explicitly open until verified.

## Disjoint File Ownership (frozen on feat/t06-integration)

The table below is the binding ownership contract for the T06 sprint. Every path is relative to the repository root. A track may edit only the files listed in its row. No file appears in two track rows. The common integration base is frozen before fan-out; it seeds stubs and failing tests in track-owned files, and only the owning track edits those files afterwards.

| Track | Branch · worktree | Role | Exclusive files (zero overlap) | Scope |
| --- | --- | --- | --- | --- |
| Common base (frozen) | `feat/t06-integration` · `../graceread` | Codex | `docs/t06-brief.md`, `src-tauri/src/jobs/mod.rs`, `src-tauri/src/jobs/commands.rs`, `src-tauri/src/jobs/base_tests.rs`, `src-tauri/src/jobs/test_support.rs`, `src-tauri/src/library/mod.rs`, `src/direct/jobs.ts` | Shared Rust types, error enums, job states, `JobStore`/`ProviderTransport`/`DocumentCatalog`/`PageRenderer`/`CredentialStore` traits, in-memory fake `JobStore`, frozen TS IPC signatures, permanent failing regression tests. Not edited by Tracks A–D. |
| A | `feat/t06-job-store` · `../graceread-t06-store` | builder-pro | `src-tauri/src/library/schema.sql`, `src-tauri/src/library/store.rs`, `src-tauri/src/library/job_store.rs`, `src-tauri/src/library/tests.rs` | SQLite 2→3 migration, STRICT `jobs` table, atomic state transitions, recovery (`uncertain` never auto-replays), storage unit tests. |
| B | `feat/t06-authority` · `../graceread-t06-authority` | builder-pro | `src-tauri/src/jobs/policy.rs`, `src-tauri/src/jobs/runner.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/sarvam/mod.rs`, `src-tauri/src/sarvam/scan.rs`, `src-tauri/src/sarvam/client.rs` | Central Rust authorization, in-memory single-use window-bound grants (`preview_action` → `start_job`, bound to `(action, target_id, scope, params)`, never persisted to SQLite), chapter-boundary guard, legacy provider bypass removal/gating, scoped OCR transport, cancel/resume, inline unit tests. |
| C | `test/t06-scope-fixtures` · `../graceread-t06-fixtures` | builder | `src-tauri/src/jobs/contract_tests.rs` | Brand-new isolated test file for adversarial fixtures, chapter isolation, fault/replay injection and sanitization invariants. Must not edit `library/tests.rs` or any file owned by A/B. |
| D | deferred (Codex UI) | Codex | `src/App.tsx`, `src/direct/**`, `tests/direct-desktop.py` | React UI, Settings, Jobs/Activity, `Scan.tsx`, shared App state and desktop harness. Deferred until quota reset. `src/direct/jobs.ts` is seeded and frozen in the common base; Track D consumes the frozen signatures and must not break them. |

### Cross-track notes

- Track A owns the SQLite implementation behind the frozen `JobStore` and `DocumentCatalog` traits in `jobs/mod.rs`. It must not edit `jobs/mod.rs`, `jobs/commands.rs` or `jobs/base_tests.rs`.
- Track B owns the policy, runner, command registration and Sarvam transport. It must not edit `library/tests.rs`, `library/job_store.rs`, `library/store.rs`, `library/schema.sql` or `jobs/contract_tests.rs`.
- Track C writes tests only against the frozen traits and test support. It must not edit production modules or `library/tests.rs`.
- Track D owns the React UI and desktop harness. It must not edit Rust files or `jobs/contract_tests.rs`.
- The legacy `library::extract_page` definition remains in the frozen `library/mod.rs` during the sprint; Track B removes it from `lib.rs` registration and Track D removes its frontend caller. Final integration cleanup may delete the dead definition after all tracks land.
