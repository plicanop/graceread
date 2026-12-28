# T05 · Headquarters checkpoint

[Brief](../t05-brief.md) · 2026-12-28 · Waiting for owner review

WebKitGTK rendered the [test entry](../../tests/headquarters.tsx) on isolated virtual KWin Wayland at 1240 × 820. The captions are outside the captured viewport. Titles, positions and examples are fixture inputs. The SVG follows the first expression in Olah’s Computational Graphs section. Production has no seeded library, editions or discoveries.

| | |
| --- | --- |
| [Desk and archive](desk.png) | [Focus and metadata](focus.png) |
| [Add](add.png) | [Drop](drop.png) |
| [Empty Desk](empty.png) | [Empty Kept](kept.png) |
| [Library](library.png) | [Test-only SVG and discovery](examples.png) |

## Evidence

- Contract commit `601efe2` recorded three intended failures. Rust tip `005ecfe` passed formatting, strict all-target Clippy and 42 tests with 8 ignored. Existing bitmap rejection test unchanged. All three linear formats restored indexed quotes with punctuation and saved position.
- Offline harness at `005ecfe` passed 12 fixtures with zero IP attempts and zero provider calls. All 11 evaluation unit tests passed. Existing PDF glyph warnings remain.
- Production build and strict separate fixture typecheck passed. No dependency or schema changes.
- `python3 tests/direct-desktop.py --headquarters` launched the built frontend with Tauri in an isolated profile and restarted it. Both runs passed the socket guard. Synthetic file-input and drop events covered .pdf, .epub, .md, .markdown, .html and .htm. Verified deduplication, archive/library counts, focus reveal, URL guidance, Kept and the session transparency control. No forced WebKit driver flags.
- This checkpoint ends at reader handoff. The old reader still requests a bitmap for all formats. Text rendering, selection, highlights, PDF-only scan UI, the full desktop matrix and one final AppImage attempt remain for checkpoint 2 and final verification. OS chooser interaction, physical drag and assistive technology remain unverified. The virtual session lacked AT-SPI.

## Direct Reader checkpoint

The owner approved checkpoint 1. Checkpoint 2 uses the production frontend in a separate WebKitGTK preview with replayed local page data from the public test corpus, a Poppler page and illustrative search and note responses. The screenshots are visual evidence only. Functional evidence comes from the separate Tauri runs.

| Reading surfaces | Interactions |
| --- | --- |
| [PDF](pdf.png) | [Ctrl+F result](find.png) |
| [Flowing EPUB](flow.png) | [Highlight and note](notes.png) |
| [Olah asset warning](warning.png) | [Reduced motion and transparency](reduced.png) |

PDF retains the original page image and selectable overlay. Other formats render only ordered React text spans from the baseline index. Word ranges remain zero-based and half-open. The index has no paragraph boundaries or original whitespace. Tables, equations and code may lose layout. No source HTML, source styles or remote assets are loaded. Local import remains available while URL retrieval and composition await their designated milestones.

The Tauri matrix exercises backwards selection from the start of a later token into separator whitespace, including punctuation. It compares painted words and database ranges, tries Ctrl+O, a file change, drop and URL paste while a draft is open, then saves, restarts, edits and deletes. The hostile snapshot tests inert script and image handling. The browser and overlay half of Olah remains with T11.

### Verification on 2026-12-28

- Rust formatting, strict all-target Clippy, 42 default Rust tests (8 ignored), production TypeScript/Vite build and separate strict fixture typecheck passed. All 11 evaluation runner tests and 12 offline fixtures passed with zero provider requests. Existing PDF encoding warnings remain.
- All four full Tauri cases passed on virtual KWin Wayland, with absent and populated isolated test keyring entries on host networking and in a loopback-only namespace. Each included 93 seconds idle and an actual restart. All eight launches recorded zero external socket attempts. The separate Headquarters run passed both launches. No live extraction or other paid request was made.
- The matrix verified exact three-word selections and restored quotes on EPUB, Markdown, static HTML and Olah, including the essay’s saved scroll fraction. No forbidden bitmap or extraction command was observed in the text flow. Draft protection and focus return passed. Scan controls appeared on the image-only PDF and stayed absent on readable PDF and text sources.
- Synthetic GTK pointer motion and focus in WebKitGTK separately reached hover-only and focus-only states with identical metadata and opacity 1. The matrix verified the shared CSS rule, session-controlled solid Glass and a computed 120 ms opacity transition without translation. Disabling GTK animations did not reliably activate the media query. System preference propagation, AT-SPI, physical drag and native chooser operation remain unverified.
- During development the first tracing attempt stalled and a quick restart coincided with a frontend rebuild. The final matrix used test-server instrumentation and one fixed frontend build. No test failures were skipped.

### T13 packaging handoff

Ran `npm run tauri build -- --bundles appimage` once. Release compilation finished in 1m 49s. Stopped the bundler after more than three minutes total while it remained at the GitHub AppRun-x86_64 download. No new AppImage was verified. T13 must complete packaging and test the resulting artifact.

Launched the new compiled release binary twice under virtual KWin Wayland in a network namespace without routes. Both launches opened the isolated populated SQLite library and attached Wayland buffers with zero IP attempts. Integrity checks passed. All seven document positions and five notes matched before and after both launches. The detailed interaction matrix used Tauri dev with built assets.

### Pre-merge recovery verification · 2026-12-28

Verified code commit `0d7560ee4b9632e802e8ed4895f397e75830afa1` on `feat/t05-headquarters`. The checkout was clean at this hash before and after the gates. The immediately following evidence commit changes only `docs/t05-review/README.md` over that verified code commit.

| Gate | Observed result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` in `src-tauri/` | Both passed |
| `cargo test` in `src-tauri/` | 42 passed, 8 ignored, 0 failed. The existing text-format bitmap rejection regression passed. |
| `npm run build` | TypeScript and Vite passed |
| `python3 -m unittest discover -s tests/evaluation -v` | 11 passed |
| `python3 tests/evaluation/run.py` | 12/12 offline fixtures passed, zero IP attempts and zero provider requests |
| `python3 tests/direct-desktop.py` | 4/4 cases passed on virtual KWin Wayland. Host and loopback-only networking each ran with absent and populated test keyrings, 93 seconds idle and a restart. All eight launches recorded zero external socket attempts. |

Each fresh launch exercised `positionRecovery()` in `tests/direct-flow.js`. The test injected two failed position writes through the test-only IPC wrapper. A background failure surfaced in the reader and explicit discard retained the previous position. A pending write rejected after Desk was clicked. The reader stayed open with a safe alert and both recovery actions. Retry used real Rust and SQLite, closed the reader and restored the exact saved position on reopen. No live provider calls or credits were used. The existing T13 packaging handoff remains unchanged. No AppImage rerun was performed.
