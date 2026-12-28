# GraceRead decision log

**2026-12-28 · Confirmed by the product owner in the V1 concept check.** The entries under Accepted decisions share this confirmation date. They supersede the earlier literary EPUB roadmap. They describe binding choices, independent of implementation progress.

Read [the product contract](PROJECT.md) for behaviour and [the task register](TASKS.md) for verification. Append future consequential changes with a date, status, reasoning, consequences and the ID they supersede. Preserve the original entry.

## Accepted decisions

### D-001 — Focus V1 on understanding technical material

**Accepted.** Readers can sustain attention yet lose their train of thought when a document assumes missing knowledge or sends them to another tool. Optimise for understanding and reconstruction. Keep the complete ten-step journey across a narrower range of works. Literary reading, a general chatbot and a personal knowledge graph fall outside V1. Long books retain direct reading. Full-book orchestration and the Rolling Concept Ledger wait for V2.

### D-002 — Start a new data generation

**Accepted.** V0.1.0's browser stores reflect a different product. Do not build an importer for historical libraries, progress, annotations, cards or chats. Leave those stores untouched. Readers can import original files afresh. Keep the existing OS keyring lookup compatible using service `com.graceread.app` and account `sarvam`, verified against [the app identifier](src-tauri/tauri.conf.json) and [credential adapter](src-tauri/src/sarvam/credentials.rs). Preserve Git history and reuse working code where it meets V1 requirements.

### D-003 — Make Rust the owner of shared, durable state

**Accepted.** Two independent webviews need one authoritative view of a document, its edition, jobs and reading state. Use versioned SQLite schemas and structured files under local application data. Both surfaces go through typed Rust operations. Keep publications readable from saved data when a model changes or disappears. Forward migrations from V1.0 must preserve content, anchors, history and relationships. An incomplete write or failed upgrade must leave the last committed state recoverable.

### D-004 — Normalise sources progressively

**Accepted.** A file extension says little about intellectual scope. Use local adapters to build the baseline Document IR. Preserve immutable source versions and stable anchors. Enrich the same model on authorisation. Downstream processing shares one representation across PDF, arXiv, EPUB, Markdown and static technical web content. Preserve structured mathematics when available. Snapshot web content locally and exclude embedded application execution.

Use extraction integrity, separability and reasoning budget to decide whether full composition or a selected chapter is appropriate. Expose missing structure. An arbitrary page count alone cannot certify suitability.

### D-005 — Make local reading a hard authorisation boundary

**Accepted.** Import, reading, search, navigation and local pre-flight consume zero AI credits. URL import may retrieve source material. A separate updater may check for releases without document context. Retire automatic Prism prompts, unsolicited OCR and passive cloud analysis. A user invoking AI on one passage grants access only to relevant bounded context. A document-wide or chapter-wide action names its scope before work begins.

Keep all provider access and credentials in Rust. Connect directly to Sarvam with the reader's own key. Guide setup on demand, protect secrets with the OS credential store and fail closed if it is unavailable. Keep direct reading available. No GraceRead proxy, account service, local inference runtime or sync backend. Explain provider processing separately from local retention.

### D-006 — Publish stable editions with a personal layer

**Accepted.** Readers remember where ideas and figures were introduced. Separate immutable source, composed edition, personal exploration and deliberate revision. Save one primary edition with reproducible visual states, writing, scripts and references. Restore position and exploration context without regenerating content. A fresh intention can produce a new version without destroying the old one. Advanced management is deferred.

### D-007 — Preserve provenance and epistemic status independently

**Accepted.** An author's speculation is source material. An external experiment may support only a prediction about this paper. Carry origin, locator and evidential status through every transformation, including narration and diagrams. Check generated statements against the underlying source. Cite relevant external evidence and identify hypotheses. Avoid converting missing evidence into a negative finding.

Explicitly requested research may use MCP tools for cited or related work. Reveal relevant external destinations and limit query material to the investigation. Do not give tools automatic access to private documents, captures or the library. Ordinary reading and composition have no dependency on external literature searches.

### D-008 — Plan comprehensively and render by reversible beats

**Accepted.** A fast shallow pass would undermine the product. Map the work, show a truthful evolving blueprint, prioritise concepts, compose essential material and verify it before publication. Keep specialised detours on demand. A beat binds a point in the argument to source evidence, visual state and a spoken script. Scroll and narration share the sequence. Each beat supports direct access, reverse navigation and restoration.

Require full understanding at the selected depth with no mandatory controls. Prefer annotations over clear author figures. Fill gaps with curated interactive modules and constrained SVG or reactive controls. Use shared design tokens, local assets and isolated rendering. Check visual and factual fidelity separately. Use a simpler verified fallback or expose an unresolved gap. No arbitrary generated code, bespoke simulation engine or proprietary visual language.

### D-009 — Use the paper, ink and glass design language

**Accepted.** Preserve concentration through visual hierarchy. Use solid archival paper for reading, precise ink for meaning and sharp frosted glass for controls. Use full pills or sharp frames. Apply motion only to explain change. Respect keyboard focus and reduced motion.

Headquarters opens on active work and the archive. Derive SVG plates from real structures. Uncomposed items remain typographic. Keep navigation in the top-centre capsule. Retire the physical bookshelf, permanent sidebar, standalone Chat and decorative dashboard elements. [F06–F13](PROJECT.md#the-desktop-experience) govern the detailed interactions.

### D-010 — Keep the desktop companion independent and bounded

**Accepted.** A question in another application should preserve the reader's flow. A global shortcut brings up one companion that moves between pill, quick access, temporary capture and an expandable paper workspace. It shares state with headquarters, including when headquarters is minimised. Use explicit selections, clipboard intake or working snapshots. Avoid continuous screen observation, live tracking of another application's layout and a second full reader.

Collapse retains context. Dismissal is quiet. Keep saves a durable artifact with honest provenance. Group by a reliable source when possible, never invent a Library entry. An unrelated active publication receives nothing automatically. A relevant optional attachment requires the reader's choice. The owner subsequently resolved temporary pinning in [O-01](#closed-decisions).

### D-011 — Adapt assistance while preserving intellectual depth

**Accepted.** Known Ground tracks concept-level observations, tentative familiarity, demonstrated understanding and corrections separately. Explain and allow correction of assumptions. A saved explanation signals interest. A skipped equation proves nothing about competence. Use the reader's strengths to approach difficult material. Leave substantial changes to deliberate recomposition. No assessment requirement or profiling dashboard.

### D-012 — Separate narration, conversation and memory

**Accepted.** Narration is a directed, self-contained spoken account of the same beats. Its language can differ from the text. Preserve precise terminology, uncertainty and meaning across languages and code-mixed registers. Listening does not require enabling a microphone.

Activate thinking sessions explicitly. Let the reader ramble and self-correct. Silence never ends a thought. Short requests deserve short answers, and critique waits for handover. Yield on interruption. Headphones are acceptable for reliable V1 interruption.

Keep raw material ephemeral. Promote only selected results through the small closing card. The overlay's optional Keep action must not introduce a dismissal prompt. Known Ground separately supports silent or reviewed updates from final demonstrated understanding. Neither mode retains discarded thinking.

### D-013 — Critique meaning before drawing corrections

**Accepted.** Extract a symbolic sketch graph from a shared photo and speech. Preserve groupings, layout, uncertainty and optional image anchors. Clarify ambiguity, then compare with the verified blueprint and original evidence. Graph differences are candidates for review. An absent arrow may be unfinished or deliberately abstracted.

Render an inspectable reconstructed critique in V1. A selected critique must stand alone without the session photo. Pixel-aligned annotation of the original image is deferred.

### D-014 — Prove model roles through repeated experiments

**Accepted.** Use Sarvam's ecosystem deeply where it improves the same reading journey. Keep provider access, model configuration, tool orchestration, structured output validation and presentation separable. A routing decision cannot verify a derivation. Verify actual API behaviour with live experiments and compare model combinations with a simpler baseline. See [candidate integrations](#candidate-integrations).

Keep the five papers and one essay as repeatable quality benchmarks. Require unseen documents, messy inputs, real desktop use, stress, failure recovery and human assessment alongside automation. Never special-case a test paper or make a demo path eligible for release.

### D-015 — Validate one native desktop first

**Accepted.** Arch Linux with KDE Plasma Wayland is the only mandatory V1 target and remains primary through early V2. Isolate platform integration behind Rust interfaces. Evaluate GTK layer-shell for anchoring, XDG desktop portals for shortcuts and capture, KDE blur and actual audio devices on the target. Validate permission denial and recovery. Windows CI is optional only when effectively free and non-blocking. Defer macOS and certified multi-OS parity.

### D-016 — Deliver consent-based upgrades

**Accepted.** Use GitHub Releases, a signed AppImage, Tauri 2's `tauri-plugin-updater` and a static `latest.json` produced by CI. Under [Tauri's updater contract](https://v2.tauri.app/plugin/updater/), sign the update artifact and publish its signature in the manifest. Keep the public key in `tauri.conf.json` and the signing key strictly in CI secrets.

Check quietly on startup and manually in Settings for self-updatable bundles only. Show version and notes in a restrained glass notification. Obtain explicit consent before download, installation and restart. Respect active reading and thinking. Test rejection of invalid artifacts and upgrade continuity with populated V1 stores. Package-managed builds stay silent.

## Implementation decisions

### D-017 — Preserve the original PDF and index its page coordinates

**2026-12-28 · Implemented in T01.** This applies D-002 through D-005 and supersedes no product decision. The Rust [PDF adapter](src-tauri/src/library/pdf.rs) runs the installed [Poppler utilities](https://poppler.freedesktop.org/) as separate processes. On Arch, install [poppler](https://archlinux.org/packages/extra/x86_64/poppler/) for `pdfinfo`, `pdftotext` and `pdftoppm`. Using the same parser and crop box keeps word coordinates and page artwork together. The reader gets structured data and PNGs. Document scripts and generated HTML never run in the webview.

The Arch package supplies maintained GPL tools independently of the application. This avoids distributing another rendering engine or linking Poppler into Rust. It adds a host dependency and process startup per render. Verify this dependency on a clean machine before distribution. Revisit redistribution and licence obligations if bundling the executables. PDF.js would move parsing into JavaScript and PDFium would require distributing or locating a native library.

- The source ID is the lowercase SHA-256 digest of the original bytes. The [store](src-tauri/src/library/store.rs) stages a private file, commits the immutable copy under `v1/sources/<id>.pdf` and transactionally records the index in `v1/library.sqlite3` under Tauri's local app data directory. Identical bytes retain their original notes, index and position, including under a different filename. Changed bytes identify a new source.
- [SQLite schema 1](src-tauri/src/library/schema.sql) uses `PRAGMA user_version` and refuses newer schemas. [Document IR 1](src-tauri/src/library/ir.rs) stores a baseline per one-based source page. A word has text and a rectangle expressed as fractions of the visible page from its top left. The page text joins those words with single spaces. A location consists of a source ID, page and optional zero-based, half-open word range. Rust validates the range and derives the quoted text. Reading position stores page and fractional vertical scroll separately.
- A sparse page can receive an explicitly requested transcription. Its text and page-level hits remain separate from the source words. Future enrichment must retain the original range boundaries or migrate anchors explicitly.
- [rusqlite](https://docs.rs/rusqlite/) (MIT) bundles SQLite to keep version support consistent. [roxmltree](https://docs.rs/roxmltree/) parses bounded batches of Poppler XML. [sha2](https://docs.rs/sha2/) identifies sources and [tempfile](https://docs.rs/tempfile/) stages imports in the destination directory. These last three crates offer MIT or Apache-2.0 licensing.

## Candidate integrations

The product obligations above are accepted. The following assignments are **proposed experiments**. The [Sarvam catalogue](https://docs.sarvam.ai/api/getting-started/models) and [Document AI results contract](https://docs.sarvam.ai/doc-ai/parse/response-format) inform the shortlist. Check support and workspace access again at evaluation time.

| Candidate | Experiment and evidence needed |
| --- | --- |
| Sarvam Vision / Document AI | Check reading order, bounding boxes, equations, tables, figure regions and confidence against local anchors. Use only for approved extraction. |
| Sarvam 105B, 105B Conversations, Token Factory | Compare deep planning, reasoning, evidence review, dialogue, structured output and tool use by task. Assess error propagation across passes. |
| Gemma 4 31B, Clef | Evaluate multimodal graph extraction and verification. Test rendered figure decisions separately from mathematical or scientific validity. |
| Sarvam Prism | Test fast routing on structured text within an authorised request, including scope triage, visual treatment, overlay expansion and relevance. No autonomous reading telemetry. |
| Saaras, Bulbul, Dictate, Voice Agents | Benchmark dictation, turn boundaries, latency, interruption, spoken precision and beat timing. A service must respect context and retention limits. |
| Mayura, Sarvam Translate and language models | Test supported language/register pairs against human judgments of terminology, code-mixing and evidential precision. |
| Embeddings and retrieval | Evaluate if they improve approved evidence retrieval. Baseline IR and local search remain independent of external embedding calls. |

## Closed decisions

### O-01 — Independent temporary pins

**Deferred beyond V1 · Owner-approved 2026-12-28.** This closes the pin question in D-010. V1 keeps one [F12 overlay](PROJECT.md#f12--desktop-overlay-and-kept) with an edge pill, compact voice/text access, temporary full-screen region capture and a movable, resizable visual workspace. Deliberate Keep saves selected discoveries to Kept.

The [T03 probe](docs/t03-wayland-validation.md#o-01--temporary-pins) shared state with a hidden pin. Each detachable floating temporary pin window adds a surface, a web process in the probe and a separate dismissal path. Pins can outlive their permission context or appear in a capture. Reconsider only after measuring acceptable multi-pin surface and web-process costs and proving single-action cleanup and capture exclusion.

## Open decisions

Two questions remain open.

| ID | Owner and decision point | Evidence required |
| --- | --- | --- |
| O-02 | Intelligence engineering and product, before selecting production routes | Compare authorised model and orchestration candidates on fidelity, context handling, latency, cost and failures. Record versioned evidence and reasons. |
| O-03 | Evaluation and product, before release qualification | Establish repeatable numerical targets on representative and held-out material. Preserve hard zero-AI, integrity, accessibility and recovery requirements regardless of scores. |
