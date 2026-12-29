# T08 · Integrated reading review

`VERIFIED_CODE_SHA=f2c4dde61c26467898c97500f0ea9c78bfed388a`
`feat/t08-integration` · Arch Linux · KDE KWin Wayland · 29 December 2026 IST

**Owner pixel review pending.** [Open the annotated walkthrough](review.html) locally. Toggle the numbered markers or click any image to inspect the original 1360 × 940 Spectacle PNG. The screenshots use an isolated virtual KWin display with a 1240 × 820 Tauri content area.

## Offline gates

| Gate | Result | Observations |
| --- | --- | --- |
| `cargo fmt --check` | PASS | Run in `src-tauri` |
| `cargo clippy --locked --all-targets -- -D warnings` | PASS | All targets |
| `cargo test --locked` | PASS | 203 passed, 0 failed, 8 ignored |
| `npm run build` and `node_modules/.bin/tsc --strict --noEmit` | PASS | Vite built 45 modules |
| `python3 tests/direct-desktop.py --radii` | PASS | Full `src/` tree, including legacy CSS and shared radius tokens. 0 intermediate radii |
| `python3 -m unittest discover -s tests/evaluation -v` | PASS | 11/11 contracts |
| `python3 -m unittest discover -s tests/evaluation/t07 -v` | PASS | 4/4 fixture tests |
| `python3 tests/evaluation/run.py` | PASS | Manifest 2026-12-28.2, 12/12 cases, 0 IP attempts, 0 provider requests |
| `python3 tests/direct-desktop.py` | PASS | Schema 5 throughout. 4/4 Direct cases with restart and 3/3 native chapter launches. 0 external socket attempts |
| `python3 tests/direct-desktop.py --headquarters` | PASS | 2/2 launches, import and restart. 17 + 5 loopback calls, 0 external attempts |
| `python3 tests/direct-desktop.py --composition-preview` | PASS | 2/2 WebKit runs, normal and reduced motion. 9 loopback calls each, 0 external attempts |

The [runner](../../tests/direct-desktop.py) serves the built frontend to the Tauri development binary in disposable profiles. The [chapter transport](../../src-tauri/src/composition/pipeline/desktop.rs) uses scripted responses inside a loopback-only network namespace. Rust handles verification, SVG rendering, IPC, keyring status and SQLite. The separate WebKit preview uses mock IPC. The socket guard checks application process trees under `strace` and permits only the assigned loopback server. No live Sarvam calls or credits. Spend ₹0.

Each Direct case ran for 93 seconds idle and restarted, crossing host and loopback-only networking with absent and populated disposable keyring entries. Each recorded 14 + 10 loopback calls. Chapter start, checkpoint resume and keyless reopen recorded 13 + 15 + 5. Across all 13 native launches the trace counted 151 loopback calls and **zero external attempts**. Both WebKit previews are counted separately.

An initial full run at `4d92b0e` failed a fixed 300 ms opacity sample after idle. The revised harness waits for the focal work to match `:focus-within` and its metadata to reach full opacity. The shorter diagnostic run is excluded from the table.

## Integration checks

- [Static drawing validation](../../src/direct/Blueprint.tsx) accepts six named colour tokens with six-digit hex fallbacks. The preview inserts scripts, foreign objects, stylesheet elements, inline styles, an event handler, external paint and marker references and an external image into an otherwise valid drawing. The plate and stage fall back safely. The Desk and Library apply the plate rule and strip stage detail from a detached copy because page CSS cannot reach inside an image.
- The [frozen edition client](../../src/direct/editions.ts) is unchanged. [Rust validation](../../src-tauri/src/library/editions/validation.rs) enforces finite offsets in [0, 1], unique expansions, mutually exclusive selections and membership of both endpoints in the beat plus visual union. The [store](../../src-tauri/src/library/editions/state.rs) bounds the committed snapshot to 16 KiB, including growth from revision 9 to 10. Non-finite offsets and the exact size boundary are Rust tests. The native flow submits out-of-range offsets, ambiguous and cross-beat selections and an oversized unknown ID, then checks that the revision did not advance.
- [The desktop flow](../../tests/direct-flow.js) measures stage, artwork, diagram and inspection dimensions on both axes. It checks the selection ink and opacity on the decoded image source. WebKit canvas text metrics estimate the single-line fixture label bounds in SVG coordinates. This caught an overlap between the status glyph and “feeds” during integration. The [renderer](../../src-tauri/src/composition/topology/mod.rs) now budgets a full em for geometric symbols and a six-unit gap before the relationship label. The Rust suite separately checks cyclic and acyclic layouts.
- Native tests exercise focus and density on the Rust-rendered plate. The WebKit preview sends GTK motion events to the widget and checks actual CSS `:hover`, dismissal and 1.03× lift. The focused PNGs show keyboard focus. Physical mouse input remains a manual check.
- The five-file native batch includes Markdown, saved HTML, a technical EPUB, a byte-identical copy and a damaged PDF. Three documents enter the library. The preview separately injects an import error to verify serial processing and retry of only the failed row.
- The native beat test compares the middle beat after keyboard advance, reverse, direct jump and reverse scroll over a 360-frame sequence. The final beat adds Reservoirs through the visual and saves edge 1. The middle beat excludes that endpoint and link. The reduced-motion restart offers inline figures. The preview adds 180 scroll frames, delayed figures, resize and nonzero offset restoration.
- A SQLite trigger aborts an update. Removing it and choosing Retry commits the pending change. A competing write yields a stale revision conflict. Invalid, missing and conflict failures all keep the reader open and offer Retry and Leave without saving. Discard preserves the stored preference. Edition 1 retains edge 0, expanded detail and snoozed guidance. Edition 2 retains Streams and enabled guidance. Both reopen without the disposable key.
- Escape and **← Return to Beat 1** restore the same beat, scroll position, selected edge, expansion and citation focus. The Direct record remains on page 3 at offset 0 with the note “Direct only”.

## Legibility

| Native capture | Review focus |
| --- | --- |
| [Desk at rest](desk.png) and [focused](plate.png) | The central drawing retains the three nodes and two arrows without stage annotations. The side titles are deliberately cropped. The counter reads 01 / 04. Focus adds progress and actions. |
| [Library at rest](library.png) and [focused](gallery.png) | The first work has topology, the other three use type. The focus strip uses part of the thumbnail. Treat the small drawing as an overview. Inspect labels in the edition. |
| [Staging](staging.png) | Five files are queued. The last row requires scrolling. The reading choice remains below the list. |
| [Direct Reader](direct.png) | The Outline marks Catchments as current. Page and zoom groups share a divider. |
| [Publication](edition.png) | Compare the solid underline on “feeds” with the accented edge and endpoints. The unrelated link and Reservoirs recede to 25% opacity. The right rail marks beat 1. The selected menu label now fits. The stage labels are still small, especially the ghosted text. |
| [Source Aperture](source.png) and [return](returned.png) | The brackets enclose the read-only source. The open claim, selected relationship and citation focus survive the return. |

The captured stage has no scrollbars, tuple dumps, extra selection boxes or visible label collisions. The measurement checks both scroll dimensions against the client dimensions. The 1 px node frames belong to the original topology. The two relationship labels clear their status glyphs. This result is specific to the captured graph and font environment. Please judge thumbnail size and ghosted text at native resolution.

## Factual fidelity

The scripted chapter says “Rain feeds streams and streams supply reservoirs.” The two arrows preserve direction and verb order. The plate omits verbs, so use the stage to judge relationship meaning. “Conceptual reconstruction” distinguishes the diagram from a source figure. “Source” identifies provenance and “asserted” reports claim status. Verification checks the mapping and leaves the assertion at its original level of certainty.

The citation binds to page 2, word range [1, 8), displayed as words 2–8. It excludes the heading and includes the period. The source is Markdown with flattened layout. The crop marks frame the evidence viewport and do not imply a recovered figure crop.

The five public papers and cached essay passed extraction and anchor checks. Nine replacement characters and seven words without usable boxes remain across the PDFs. Olah browser capture and overlay await T11. These checks leave generated-edition fidelity on unfamiliar public and held-out works open.

## Remaining review

The owner’s uninterrupted 30-minute wall-clock reading pass and pixel sign-off remain open. The isolated display logged AT-SPI bus and registry errors. Keyboard and programmatic focus checks leave assistive technology unverified. Packaged AppImage review and the two-stage pre-merge audit remain separate.

[Live verification](../../TASKS.md#t07-composition-and-verification) requires separate explicit opt-ins and enforceable limits for T06 credentials and one-page OCR (≤₹20 total) and T07 composition (≤₹40 total). This run establishes no live quality, latency or billing result.
