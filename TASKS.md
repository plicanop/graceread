# GraceRead V1 — Tasks and verification

**2026-12-28 · Concept confirmed · T07 offline-complete on main · 2026-12-29.** This is the handoff for [the V1 contract](PROJECT.md). The product owner confirmed [D-001 through D-016](DECISIONS.md#accepted-decisions). The order below is a proposed engineering sequence. It does not reduce the release scope.

## Current state

T01 introduces the V1 entry point on `feature/HomePage` after the concept check at `c9122eb`. T04 adds the PDF, arXiv, technical EPUB, Markdown and static web adapters on one import path. The [frontend](package.json), [Rust](src-tauri/Cargo.toml) and [Tauri](src-tauri/tauri.conf.json) manifests still specify 0.1.0. Align release versions before testing updates.

| Area | What exists | V1 gap |
| --- | --- | --- |
| Frontend | [App shell](src/App.tsx), [desk](src/direct/Desk.tsx), [direct reader](src/direct/Reader.tsx) and [typed client](src/direct/library.ts) | See [T05 verification and handoffs](#t05-headquarters-and-direct-reading). |
| Persistence | [Rust library](src-tauri/src/library/mod.rs), [schema 4](src-tauri/src/library/schema.sql) and [baseline IR](src-tauri/src/library/ir.rs) | Forward migrations cover 1→2→3→4. Per-edition reading state awaits T08. Legacy webview stores remain untouched. |
| Intelligence | [Native credentials](src-tauri/src/sarvam/credentials.rs), [Rust jobs](src-tauri/src/jobs/mod.rs), Settings and [single-page extraction](src/direct/Scan.tsx) | See [T06 verification and open checks](#t06-permission-and-job-boundaries). See [T07 composition and live deferrals](#t07-composition-and-verification). |
| Desktop | [Tauri configuration](src-tauri/tauri.conf.json), [Rust entry point](src-tauri/src/lib.rs), [GitHub release workflow](.github/workflows/release.yml) | One primary window, no V1 overlay or signed in-app updater. Linux and Windows builds currently share a matrix. |
| Tests | [Desktop checks](tests/README.md) and the [T02 evaluation harness](tests/evaluation/README.md) exercise the webview, Rust importer and storage. | Add each future capability to the same harness and review the reference landmarks independently. |

- [x] **Discovery** — Owner confirmed the V1 concept on 2026-12-28, with model selection and numerical thresholds open. [O-01](DECISIONS.md#closed-decisions) subsequently deferred independent pins beyond V1.
- [x] **Baseline inspection** — Checked Git, manifests, source entry points, keyring lookup and current distribution workflow.

## Direct reading milestone

- [x] **T01 — Prove local direct reading end to end** · F01–F03, J01, J10, D-002 through D-005

  Start with a real, text-bearing PDF on Arch KDE Wayland in an isolated profile. Establish a small typed Rust/TypeScript boundary, versioned SQLite and file storage, a local adapter, stable source anchors and a minimal usable direct reader. Choose maintained parsers after checking fidelity, licence and packaging fit. Carry this path into later milestones.

  **Acceptance**

  - A fresh installation opens locally without key setup. Import, search, navigate, annotate, close, restart and return to the saved position and anchored annotation offline.
  - Run with both absent and existing keyring entries. Remove the passive trigger. Instrument outbound attempts with network access available as well as offline. Assert zero AI requests during import, reading, waiting, backtracking, search and reopen, including with an old enabled hint preference.
  - A scan stays local and offers explicit extraction. A corrupt input reports a useful failure without damaging the library. No V1 state is persisted by the webview.
  - Record the local source identity, IR contract, storage version, test commands and observed results. Leave legacy stores untouched.

## Build sequence

Each item needs automated unit and integration coverage plus an actual desktop check where relevant. Capture failures and limits in this file as work progresses.

### Source reading and foundations

- [x] **T02 — Establish the evaluation harness early** · D-014. The [runner](tests/evaluation/run.py) and [versioned manifest](tests/evaluation/manifest.json) cover source integrity and T01 extraction, reading order, anchors, scan detection, damaged files and network isolation. See the [baseline](#t02-evaluation-baseline).
- [x] **T03 — Validate platform constraints** · F12–F13, D-015. Complete at `28c1da5`. The [KDE Plasma Wayland validation](docs/t03-wayland-validation.md) and [isolated probe](src-tauri/examples/t03/main.rs) demonstrated solid top-centre surfaces, shared Rust state with the desk minimised and portal shortcuts. Zero Sarvam calls, zero credits and no system package changes. T09, T11 and T13 own the remaining checks. [O-01](DECISIONS.md#closed-decisions) is deferred beyond V1.
- [x] **T04 — Complete source adapters and eligibility** · F01–F03. Merged at `05272a5`. Exercise PDF, arXiv, technical EPUB, Markdown and clean web snapshots. Verify local search, position, source fidelity, offline assets, author figures, math, code and tables. Try a short technical EPUB and a long PDF. Test chapter selection where separable, missing text, incomplete pages and unsupported widgets. See the [T04 record](#t04-source-adapters-and-evaluation).
- [x] **T05 — Build headquarters and direct reading** · F06, F13. Merged on `main` with verified code `0d7560e` and documentation-only evidence `2b48524`. See the [brief](docs/t05-brief.md), [review evidence](docs/t05-review/README.md) and [handoffs](#t05-headquarters-and-direct-reading).
- [x] **T06 — Enforce permission and job boundaries** · F02–F03. Offline-complete on `main` at verified code `c88c9ac` plus evidence-only `8744383`. See the [brief](docs/t06-brief.md), [review evidence](docs/t06-review/README.md) and [open checks](#t06-permission-and-job-boundaries).

### Publication and thinking

- [x] **T07 — Compose and verify** · J01–J04, F03–F07. Offline-complete on `main` at verified code `eaf5ecb` plus evidence-only `955c651`. See the [brief](docs/t07-brief.md), [branch results](docs/t07-results.md), [integrated review](docs/t07-review/README.md) and [live deferrals](#t07-composition-and-verification).
- [ ] **T08 — Read and revisit a durable edition** · J03–J05, J10. Render isolated interactive modules, reversible beats, precise source jumps, progressive depth and snoozable guidance. Verify the uninterrupted reading test and offline reopening without recomposition. Recompose deliberately and recover both versions with their own history.
- [ ] **T09 — Narrate and think aloud** · J05–J06, F08–F09. Test spoken language independent of prose, reverse seeking, eyes-away intelligibility, explicit sessions, live context, hands-free retrieval, clarification, silence and yielding to speech. Verify using physical microphone and headphones. Check rapid turn changes, duplicate actions and stale audio.

  Prefer the [Rust CPAL microphone](src-tauri/src/sarvam/voice/microphone.rs) through ALSA/PipeWire. WebKitGTK `getUserMedia` opened a stream but this host lacked optional WebRTC (`gst-plugins-bad`) and `audiornnoise` (`gst-plugin-rsaudiofx`). Verify selected input and output, check gain and clipping, confirm a short audible local replay and repeat with a physical headset. [Replay #1](docs/t03-wayland-validation.md#microphone-and-playback) was inaudible with no confirmed headset route. Replay #2 on speakers peaked at 1.0000 with 12 near-full-scale samples. Never switch capture paths silently on denial.

- [ ] **T10 — Reconstruct and critique** · J07, F10. Run real sketch photos plus speech through extraction, clarification, source-grounded comparison and visual reconstruction. Include ambiguous shorthand, intentional abstractions, omitted arrows, wrong links, groups and cycles. Trace every critique to the source.
- [ ] **T11 — Explore externally** · J08, F05, F12. Operate all four overlay states over the browser. Verify selection, clipboard and manual capture, outside clicks, escape, explicit dismissal and scope isolation. Test requested MCP research, citations and unavailable external sources. No background search.

  - Use one Rust overlay controller. Load `libgtk-layer-shell.so.0` at runtime, initialise before realisation or first map and request explicit sizes. Use `NONE` for the passive pill, `ON_DEMAND` for text and a visible dismiss button. Default to solid `--gr-glass-fallback` when KWin reports `blurEnabled=false`.
  - Use portal GlobalShortcuts with local invocation on denial. Prefer a user-selected single ScreenCast frame with immediate session closure or require explicit preview and crop before disclosure. [Screenshot v2](docs/t03-wayland-validation.md#wayland-portals) with `interactive=true` returned the entire dual-monitor desktop and wrote to Pictures. Never infer a single-region grant.
  - Before closing, verify visible first map, click-through corners, passive focus, `ON_DEMAND` focus and Escape return to the browser, outside-click persistence, resize/reposition, window selection and crop alignment across fractional/mixed DPI, rotation and negative origins. Exercise cancellation, denial and recovery, and verify active blur apply and clear if enabled. Keep [O-01](DECISIONS.md#closed-decisions) outside V1.

- [ ] **T12 — Keep only deliberate memory** · J09–J10, F04, F11–F12. Verify closing card, dismiss-without-saving, local cleanup including interruption, both Known Ground policies, corrections and independent Kept cards. Test unrelated open documents, missing URLs, grouping and optional attachment. Reopen offline and check exact beat, saved artifacts and provenance.

### Release

- [ ] **T13 — Package, update and qualify** · D-015 and D-016. Produce a signed GitHub Release AppImage and static updater manifest. Verify the [release gates](#release-gates) on Arch KDE Wayland. Complete O-02 and O-03 using measured evidence. Windows preview must never block release.

  Install an XDG-discoverable `com.graceread.app.desktop` matching the production portal ID. The AppImage internal desktop file alone cannot establish host discovery. Check [GIO lookup and live registration](docs/t03-wayland-validation.md#portal-identity-and-t13), stable Exec after replacement and graceful direct launch without integration. On a clean host test with and without `libgtk-layer-shell.so.0`, verify PipeWire ALSA plugin discovery and exercise capture, playback and denied or absent devices.

  **T04/T13 portability requirement.** Before V1 release, bundle Poppler cleanly in the AppImage or replace it with a self-contained PDF runtime. Verify import, search and rendering on a clean host without Poppler installed. T01 keeps its system dependency for now.

## Validation suite

Run the entire [J01–J10 journey](PROJECT.md#the-ten-step-release-journey) across the five papers in headquarters. Use the appropriate source entry and the actual mathematical or visual argument of each work. Exercise the sixth work in both headquarters and a separate browser. Never add document-specific branches to production code.

| Input | Test emphasis |
| --- | --- |
| [Bitcoin — A Peer-to-Peer Electronic Cash System](https://bitcoin.org/en/bitcoin-paper) | Direct PDF import, sparse source diagrams, faithful presentation of the paper's probability mathematics and a reconstructed system sketch. |
| [LocateAnything](https://arxiv.org/abs/2605.27365) | Dense architecture figures, figure-region anchors, parallel decoding and speech-assisted reconstruction of component relationships. |
| [Observation of Gravitational Waves from a Binary Black Hole Merger](https://arxiv.org/abs/1602.03837) | Waveform annotation, measured evidence, uncertainty and statistical meaning in multilingual speech. |
| [Robust circadian clocks from coupled protein modification and transcription-translation cycles](https://arxiv.org/pdf/1004.2821) | Coupled feedback loops, direction and cyclic dependencies. Check that comparison preserves cycles. |
| [Navier-Stokes lost in translation](https://arxiv.org/abs/2610.08144) | Precise notation and the difference between a formal statement and the natural-language claim it purports to verify. |
| [Olah — Calculus on Computational Graphs](https://colah.github.io/posts/2015-08-Backprop/) | Import the article for composition and direct offline reading. Independently capture Factoring Paths in the browser through selection, clipboard and region capture. Check the same relationship in compact and expanded views. |

### Harness contract

1. Keep a versioned fixture manifest with source URL, edition or revision, content digest, test intention, anchor references, human-reviewed expectations and uncertainty. Isolate benchmarks from production logic. Add held-out papers, damaged PDFs, scans, missing figures and unfamiliar subject matter.
2. Separate deterministic local checks, explicitly authorised live evaluations and end-to-end desktop runs. Instrument provider calls and requested scope. Require real provider results for live claims. Use disposable profiles and consented test material. Keep private data and secrets out of test reports and fixtures.
3. Record repeatable run metadata, including build, environment, model and prompt versions, configuration, latency distributions, resource usage, request counts, available cost data and failure reasons. Report pass, fail or blocked for each stage and journey step. Preserve a sanitised report for comparison.
4. Score reading order and anchor accuracy, IR coverage, blueprint relationships, supported versus unsupported claims, graph differences, false critiques, visual fidelity, audio alignment and multilingual preservation of evidence. Include human inspection of diagrams, narration and a reader's independent explanation. Compare configurations on the same inputs.
5. Stress long sessions, rapid interaction, cancellation, rate limiting, dropped connections, permission changes and repeated reopen/update cycles. Measure the 3–5 minute and 5–10 second targets. Calibrate O-03 before qualification. Averages cannot excuse a fabricated finding, an unauthorised call or data loss.

## Release gates

- [ ] **Build and boundaries.** Strict TypeScript, Rust formatting and lint, unit and integration suites, typed command validation and actual packaged desktop launch. Verify source content cannot execute scripts or invoke privileged operations.
- [ ] **Editorial acceptance.** Run J01–J10, both Olah surfaces and held-out works. Check the complete zero-click reading path, keyboard-only operation, reduced motion, source retrieval and language fidelity. Record human review alongside the automated reports.
- [ ] **Privacy and recovery.** Verify zero AI for direct reading, bounded disclosure, native keyring failure, no unselected session material in durable files or logs, and clean recovery from interruption. Exercise denied portal and audio permissions, network loss, invalid credentials, throttling and storage failures.
- [ ] **Upgrade continuity.** With populated V1 data, test a valid signed AppImage update and an invalid signature. Check consent, active-session deferral, manual and startup checks and package-manager exclusion. Compare source files, edition content, anchors, personal artifacts, Known Ground and positions before and after forward migration. Test interrupted migration recovery.
- [ ] **Release evidence.** Link build IDs, target environment, current harness results, live experiments, unresolved failures and upgrade evidence here. Review all required gates before declaring V1 ready.

### Verification status and handoff

#### Host prerequisites (Arch Linux)

- `strace`, `python` and `poppler` for local PDF evaluation. Cache the locked Cargo dependencies first. Only the optional public fixture download needs `curl`.
- `nodejs`, `npm`, `base-devel`, stable Rust via `rust` or `rustup`, `webkit2gtk-4.1`, `gtk3`, `wayland` and `alsa-lib` for the [application build](README.md#run-on-arch-linux-with-kde-plasma-wayland).
- `imagemagick`, `libsecret`, `iproute2`, `util-linux` and `ijs` for the [desktop checks](tests/README.md#t01-local-pdf-reader) on KDE Plasma Wayland.

**Use real system packages.** If a required host package is missing during a build, desktop integration or verification, pause and ask the user to install it via `pacman`. Verify the installed path and package ownership before continuing. Do not download, vendor or run temporary binaries or libraries to bypass missing packages. Only non-essential checks with explicit user approval may use a temporary workaround.

#### T01 direct reading

See [D-017](DECISIONS.md#d-017--preserve-the-original-pdf-and-index-its-page-coordinates) for identity, IR, source storage and parser selection. The [test instructions](tests/README.md) record fixture identity, host tools and profile isolation.

- The frontend build, formatting and strict Clippy checks passed. The Rust suite passed 13 tests. Six tests are opt-in. The local keyring round trip, unavailable keyring and masked native prompt checks also passed when run separately. Live provider checks were excluded.
- Rust coverage includes UTF-8 search, range validation, duplicate sources, database version refusal, rollback on conflicting bytes and recovery of a complete orphaned file. A 34-page PDF verified anchors across the 32-page extraction boundary.
- On 2026-12-28 the [desktop runner](tests/direct-desktop.py) passed all four combinations of host or loopback-only networking and absent or populated test keyring, each with an actual process restart. It launched Tauri on an isolated Arch Linux virtual KWin Wayland display with Poppler 26.12.0. All eight app launches together made **zero external IP attempts** under `strace`. Only the local test server received traffic.
- Each run imported the 12-page IJS specification, annotated three words on page 2, searched across pages, backtracked twice and waited 93 seconds with legacy hints enabled. Restart restored page 4 and the vertical offset. Following and editing the note recovered its exact quote. The image-only copy offered extraction without a request. Corrupt input left the library intact. The test detected no browser persistence changes. Visual inspection with the 42-page Ghostscript colour management manual also verified search highlights and the corrected result list.
- Built a local unsigned AppImage and verified offline launch with the populated test library. This host had Poppler installed. The isolated display lacked the AT-SPI registry, so assistive technology verification remains open. The full reading checks ran through `npm run tauri dev` and the built frontend. The package check covered launch and library display.
- T01 limits inputs to 128 MiB and 5,000 pages. Poppler output is bounded per batch and across the source. Local search lists the first 250 matches. A page with fewer than 12 alphanumeric characters offers a separate extraction action. This heuristic can include a sparse title page. Extracted text is page-anchored and separate from embedded words.
- T01 does not certify mixed-layout extraction, arbitrary rotations, OCR quality, composition, voice, desktop overlay or signed updates. Keep the full release gates open.

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
python3 tests/direct-desktop.py
npm run tauri build -- --bundles appimage
```

### T02 evaluation baseline

Run these commands from the repository root on Arch Linux with Python 3, Poppler, strace and the locked Cargo dependencies cached. Only the first command downloads public fixtures. See [runner instructions](tests/evaluation/README.md) for manual cache provisioning, prerequisites and exit codes.

```sh
python3 tests/evaluation/run.py --live fetch
python3 tests/evaluation/run.py
python3 -m unittest discover -s tests/evaluation -v
```

On 2026-12-28 all six public files matched manifest `2026-12-28.1` from an empty cache. The first instrumented local run against T01 at `aaa24b0` used Poppler 26.12.0 and strace 7.4. Bitcoin (9 pages) and LocateAnything v2 (42 pages) passed all ten sampled anchors together. LIGO v1, Circadian Clocks v1 and Navier–Stokes v1 failed ingestion. Their Poppler XML contained control characters. Downstream checks on rejected inputs were blocked. All three synthetic cases passed, including image-only detection and safe rejection of truncated bytes. There were zero attempted IP calls across the eight PDF cases. Nine runner tests passed.

The [PDF adapter](src-tauri/src/library/pdf.rs) now retries XML parsing only on an invalid XML character. It marks each forbidden glyph with U+FFFD in the text index and keeps the original PDF, word position and rectangle. The regression test failed before this fix and passed afterwards. Malformed XML and invalid UTF-8 still fail. The Poppler dependency is unchanged.

The rerun used the same manifest, pinned input bytes and expectations. **Eight passed, zero failed and one blocked.** Across the five papers, 114 of 114 pages matched their reference word counts and 25 of 25 ordered landmarks survived annotation, reopen and duplicate import. Visual inspection confirmed that the 25 sample locations matched the rendered source regions. Independent human review of extraction quality remains open.

**Host verification · 2026-12-28.** `which strace` resolved to `/usr/bin/strace` and `pacman -Qo /usr/bin/strace` confirmed `strace 7.4-1`. The offline run at `3f35184` passed the socket guard’s positive control and reproduced all fixture results in 20.932 seconds, with zero provider requests. `npm run build` also passed with the shared tokens loaded.

| PDF | Pages | Indexed words | Restored anchors | Host run | Fidelity limits observed |
| --- | ---: | ---: | ---: | ---: | --- |
| Bitcoin | 9 | 3,582 | 5/5 | 2,123 ms | No flagged glyphs or boxes |
| LocateAnything v2 | 42 | 18,802 | 5/5 | 6,735 ms | No flagged glyphs or boxes |
| LIGO GW150914 v1 | 16 | 12,556 | 5/5 | 4,203 ms | 3 replacement characters |
| Robust Circadian Clocks v1 | 22 | 16,085 | 5/5 | 3,945 ms | 2 replacement characters |
| Navier–Stokes Lost in Translation v1 | 25 | 16,000 | 5/5 | 2,785 ms | 4 replacement characters and 7 words without usable boxes |

These times include tracing, search, selected page rendering and reimport. They are single observations. The eight PDF probes recorded zero IP attempts. The [local reports](tests/evaluation/README.md) are written under `tests/evaluation/reports/` as `local.json` and `local.txt`. Downloaded sources and reports are ignored by Git.

All ten runner tests passed after adding text report coverage for fidelity warnings. Three deliberate changes to the synthetic control in memory confirmed the probe fails on reversed reading order, wrong word counts and a missing anchor. The frontend build, Rust formatting, strict Clippy, 14 default Rust tests and three additional native credential and prompt tests passed. The unsigned AppImage launched offline and initialised schema 1 on a temporary KWin Wayland display with host Poppler installed.

The desktop rerun exposed an intermittent Ctrl+F timeout after editing a restored note. The driver now waits for the editor to close and the reader to repaint before sending the shortcut. All four cases then passed with the full 93-second idle period, including offline restarts with and without a test key. Eight launches recorded zero external IP attempts. The test display lacked the AT-SPI service, so assistive technology verification remains open.

Olah's HTML digest passed. Web ingestion is complete in T04; the live browser overlay half remains pending T11. Live blueprint quality, full edition reading, multilingual narration, sketch critique, Keep and the complete journey remain pending. The separate `python3 tests/evaluation/run.py --live sarvam` command sends a single fixed synthetic prompt and may use credits. It was not run.

### T04 source adapters and evaluation

Merged on `main` at `05272a5`. The shared seam, per-format contracts and recorded deferrals are in [docs/t04-adapters.md](docs/t04-adapters.md); the T13 Poppler recommendation is in [docs/t04-poppler-portability.md](docs/t04-poppler-portability.md).

- **12/12 offline evaluation fixtures passed** under the `strace` socket guard with **0 network attempts**. Olah moved from Blocked to Passed: 1,776 indexed words and 3/3 section anchors resolved in order. The 21 remote MathJax images are unavailable offline and recorded as missing-asset observations. The live browser overlay half of Olah's verification remains pending T11.
- **Schema 1→2 forward migration landed** with a migration test, adding per-document `format`, `origin`, `revision` and `eligibility` columns. Legacy stores remain untouched.
- **Checks green:** all 38 Rust tests, 11 evaluation runner tests, strict Clippy, `cargo fmt --check` and `npm run build`.
- **T13 Poppler portability recommendation:** T02's 9 replacement glyphs are per-font TeX encoding artifacts (embedded CFF fonts), not CMap gaps, so `poppler-data` would not clear them. Bundle minimal custom Poppler CLI tools plus `poppler-data` (~25–30 MiB), invoked strictly as separate subprocesses, never linking `libpoppler` directly if the application stays closed-source, with GPL source and licence notices. Keep the host `/usr/bin` fallback and record PDFium as the permissive alternative.
- T05 completed the multi-format chooser and text rendering handoff below.

### T05 headquarters and direct reading

- **Headquarters** includes On the Desk, The Archive, Library/Kept switching, the expanded **+ Add** capsule, a drag-over drop state, matching hover and keyboard focus metadata, solid Paper and `--gr-glass-fallback`. SVG and populated Kept examples were test-only.
- **Direct Reader** retains the PDF bitmap and selectable overlay. EPUB, Markdown and static web snapshots flow as React text spans from `read_page` with zero HTML injection and zero remote requests. Indexed text can lose original layout. A failed position save keeps the reader open with **Retry** and **Leave without saving**.
- **Verified at `0d7560e`** on 2026-12-28. Rust passed 42 tests with 8 ignored, formatting and strict all-target Clippy passed, and `npm run build`, 11 harness tests and 12/12 offline fixtures passed. The full Tauri matrix passed 4/4 on virtual KWin Wayland with host and loopback-only networking, absent and populated test keys, 93 seconds idle and restart. All eight launches recorded zero external socket attempts. Zero live Sarvam requests and zero credits.
- **Separate release check** ran the compiled release binary twice offline on virtual KWin Wayland with zero IP attempts. SQLite integrity, seven positions and five notes survived. The interaction matrix used Tauri dev with built assets.
- **T07–T08** own live composition jobs and editions. **T11** owns live URL retrieval and the Olah browser/overlay half. **T12** owns live Kept captures.
- **T13** owns AppImage verification. Release compilation succeeded in 1m 49s, then the bundler stalled downloading `AppRun-x86_64` from GitHub. Native OS chooser interaction, physical drag, AT-SPI and GTK `prefers-reduced-motion` propagation remain open for T13.

### T06 permission and job boundaries

- **Rust authority.** SQLite 2→3 adds a `STRICT` job journal. Startup recovery marks interrupted sends `uncertain` before first journal access and never silently repeats a paid submission. Rust enforces scope through expiring, window-bound, single-use grants held in memory. The commands are `preview_action`, `start_job`, `list_jobs`, `cancel_job` and `resume_job`, with `job_changed` events. All seven legacy provider bypasses are closed.
- **Reader controls.** `sarvam_connect` saves locally without inference. Settings handles credentials, a separate connection test and External Activity. [Scan.tsx](src/direct/Scan.tsx) offers non-blocking disclosure before sending one selected sparse PDF page for OCR.
- **Four Rust audit fixes** redact storage and render errors (`2df62fc`), distinguish dormant checkpoints from active runners (`ed9703e`), recheck OCR credentials and notify pending retrievals (`54c767d`), and recover interrupted sends on first access (`c88c9ac`).
- **Offline evidence · 2026-12-29.** Formatting, strict all-target Clippy, 128 Rust tests (8 ignored), the separate unavailable-keyring test, `npm run build`, 11/11 harness tests and 12/12 offline fixtures passed. The virtual KWin Wayland matrix passed 4/4 including one isolated rerun after compositor exit. Zero external socket attempts, zero live Sarvam calls and ₹0 spend. Injected UI checks do not establish live transport or billing.
- **Follow-up.** T07 added both outstanding concurrency tests covering simultaneous starts from separate processes and credential replacement during an in-flight status read. Independent permission and integrity review remains open before live verification.

### T07 composition and verification

- **Durability.** The transactional SQLite 3→4 migration adds composition journal actions, durable checkpoints, immutable edition versions, a primary edition pointer, beats, evidence references and publication assets.
- **Scope and composition.** Rust authorises `ComposeFull` and `ComposeChapter`. Sentinel tests exclude adjacent chapters from the input and prompt prefix. The bounded, cancellable six-pass pipeline includes Sarvam 105B transport and a static prompt-prefix caching hook. Strict blueprint, topology and evidence checks precede trusted SVG rendering. Conservative lexical checks can reject valid paraphrases.
- **Desktop.** Desk composition shows incremental SVG strokes as blueprint discoveries arrive and uses verified topology for the finished plate. The [integrated review](docs/t07-review/README.md) supersedes the earlier pending UI and desktop status.
- **Offline gates · 2026-12-29.** Formatting, strict all-target Clippy, 181 Rust tests (8 ignored), `npm run build` (36 modules), 11/11 evaluation contracts, 4/4 T07 fixtures and 12/12 offline corpus cases passed. Virtual KWin Wayland passed 4/4 Direct cases, 3/3 native composition and recovery launches with scripted transport, and Headquarters plus restart. Zero external socket attempts, zero live Sarvam calls and ₹0 spend.
- **Separate opt-ins after T08 lands.** Inspect the live edition end to end in the beat reader. Confirm approval and enforceable limits separately for T06 (native key entry, one key test and OCR of one sparse PDF page, **≤₹20 total**) and T07 (compose one or two short public fixtures with Sarvam 105B, **≤₹40 total**). Stop on uncertain cost or submission status. The existing synthetic classification probe cannot verify composition. Measure quality, latency, provider billing and reported cache use against [D-014](DECISIONS.md#d-014--prove-model-roles-through-repeated-experiments) and [O-02/O-03](DECISIONS.md#open-decisions). Routing comparisons and release thresholds remain open.

**Next task — T08.** Read, inspect and revisit durable editions offline. Full-book processing, ambient awareness, direct photo markup and platform expansion remain deferred.
