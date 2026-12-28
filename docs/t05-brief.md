# T05 — Headquarters and direct reading

Proposed against `393acb05`. [Task](../TASKS.md#source-reading-and-foundations) · [F06](../PROJECT.md#f06--headquarters) · [F13](../PROJECT.md#f13--paper-ink-and-glass) · [Design](../DESIGN.md)

## Acceptance

- Open on **On the Desk** (resume latest active work and show real jobs), with **The Archive** below. Library holds documents and editions. Kept holds independent discoveries.
- Top-centre capsule switches Desk/Library and Kept, opens Settings and expands in place for **+ Add**. Support Ctrl+O, chooser, pasted URL and one-file drop anywhere, protecting unsaved edits.
- Only during drag, recede the canvas and show an inset hairline and “Drop to open or compose”. Accept PDF, EPUB, .md/.markdown and static .html/.htm snapshots.
- Offer optional intention, scope, **Read Directly** and **Compose Edition** in place. Retract on success, show the plate and open direct reading. Explain errors and allow retry.
- [T04 handoff](t04-adapters.md) reserves live web retrieval for T11. Accept pasted URLs with local file guidance, no fetch. Disable composition with a reason until T06–T07. Never simulate success.
- Uncomposed plates are typographic. Finished plates use actual verified topology in SVG. At rest show artwork, title and a 1px rule only with reading progress. Kept shows title and captured detail.
- Hover and focus-within reveal available authors, year, format, progress/beat and quick actions, or Kept origin, time and context. Keep actions reachable throughout. Never invent metadata.
- Verify SVG and Kept components with real structure and consented examples in tests only. Show honest empty states. Live job/edition and saved discovery integration await T07–T08 and T12. Record these gates as pending.
- Navigate by arrows, previous/next and number, zoom, Ctrl+F, jump to matches and notes, annotate a selection or whole unit, edit/delete and return to Desk. Flush position and restore unit, scroll fraction and quotes after restart.

## Rust ↔ TypeScript contract

Retain [registered commands](../src-tauri/src/lib.rs) and [client](../src/direct/library.ts). Tauri args use camelCase. Failures reject with a safe string. Numeric fields are JS numbers. No new command.
- `import_pdf(raw ArrayBuffer, headers={"x-source-name":base64(UTF8(file.name))}) → Source` for all four. Reject empty or >128 MiB, cap encoded name at 2048 bytes. Rust detects format. Duplicate bytes retain identity.
- `list_documents() → Source[]` in descending opened order. Open the selected or imported Source at its saved page and offset via read_page. No separate open IPC.
- `Source = {id:string,title:string,pageCount:number,page:number,offset:number,format:"pdf"|"epub"|"markdown"|"html"}`. Rust already returns format. Add it to TS.
- Proposed additive Source fields on both paths from schema 2 are `origin:string|null, revision:string|null, eligibility:Eligibility|null`. Preserve null for migrated records. No schema change.
- `Eligibility = {triage:"full"|"chapters"|"deferred",chapters:{title:string,first_page:number,page_count:number}[],observations:string[]}`. Retain stored snake_case inside chapters. Surface missing assets and fidelity limits.
- `read_page({id,page}) → {words:{text:string,rect:[number,number,number,number]}[],sparse:boolean,transcription:string|null}`. One-based PDF page, EPUB spine item, Markdown section/preamble or single HTML essay.
- `render_page({id,page}) → ArrayBuffer` (PNG, PDF only). Overlay indexed words using fractional left/top/width/height. Restrict scan extraction to explicitly invited sparse PDF pages in Rust and UI.
- `save_position({id,page,offset}) → void` with offset in [0,1]. Use Rust storage only. `Anchor = {page:number,range:[number,number]|null}` uses zero-based half-open word indices or null for a whole unit.
- `search_document({id,query:string}) → {hits:{anchor:Anchor,snippet:string}[],truncated:boolean}` with at most 250 hits.
- `list_notes({id}) → {id:number,anchor:Anchor,quote:string,body:string}[]`. Rust derives quotes from the immutable index.
- `save_note({id,noteId:number|null,anchor:Anchor,body:string}) → void` (null creates), `delete_note({id,noteId:number}) → void`. Refresh after writes.

## Rendering and privacy

- EPUB, Markdown and web use read_page alone. Render each unit as flowing React text with selectable indexed spans. Zero rectangles mean unknown position. Preserve token order and disclose flattened layout, sparse text and unavailable assets.
- Keep `library::tests::text_formats_keep_their_index_but_report_no_page_rendering` intact. Add all three text-format cases for readable words, anchors, notes, restoration and bitmap rejection. Assert UI never requests their bitmap or OCR. Retain PDF success.
- Zero remote requests, AI calls or credits through import, idle, navigation, search, annotation and reopen. No source HTML injection, dangerouslySetInnerHTML, remote images, CSS, scripts, frames, fonts or MathJax CDN. Render strings as text. Any HTML alternative requires DOMPurify ≥3.5.0, strict allowlists and blocked external URLs.
- [T03](t03-wayland-validation.md#platform-choices) and [tokens](../src/styles/tokens.css) govern WebKitGTK. Solid Paper under text, Glass controls, no reliance on backdrop-filter for legibility. Clear blur and use `--gr-glass-fallback` for reduced transparency. KWin blur only on separate transparent native surfaces. No Intel WEBKIT_* overrides.
- Sharp frames, 9999px pills, editorial sans, math and mono stacks, sparse semantic ink and visible focus. Reveal/dismiss in 150/100 ms using transform and opacity. Retarget the damped capsule without bounce. Edition transition 325 ms, strokes only for real discoveries. Reduced motion uses 120 ms opacity only.

## Ownership after approval

- [Routing](../ORCA_ROUTING.md) gives Codex T05 including the text handoff. First commit shared wire types and permanent tests observed failing for the intended reason on a common base. Freeze that contract before any split.
- Track A owns `src-tauri/src/library/{ir.rs,store.rs,mod.rs,tests.rs,adapters/mod.rs}` for metadata, PDF guards and Rust tests. Only with an approved routing exception, isolate a bounded slice for free OpenCode builder in a separate worktree. Complex builder-pro (Sarvam 1M) requires separate budget approval.
- Track B stays with Codex in `src/App.tsx`, `src/direct/**`, `src/index.css` and `tests/direct-desktop.py` for typed client, headquarters, reader, styles and desktop coverage. Reuse React, Tauri and existing Rust adapters. No new dependencies.

## Verification on the integrated tip

- From `src-tauri/` run `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.
- From root run `npm run build`, `python3 -m unittest discover -s tests/evaluation -v` and `python3 tests/evaluation/run.py`. Require all 12 offline fixtures and zero socket attempts.
- Extend and run `python3 tests/direct-desktop.py` on isolated Arch KDE Wayland with absent/test keys and host/offline networking. Trace external attempts during idle and restart. Include hostile markup, unfamiliar files, duplicate, corrupt and sparse inputs.
- Import all four via chooser/drop, search, highlight, annotate, backtrack, close and restart offline. Verify exact place and quotes, edit/delete, missing-asset warnings and intact library. Check pasted URL guidance without network.
- Review annotated screenshots with owner after each visual slice. Check keyboard/pointer parity, focus return, sizing, contrast, interrupted transitions, reduced motion and transparency. Build `npm run tauri build -- --bundles appimage` and reopen populated profile offline.
- Record results and pending gates locally. No live calls, paid workers, system packages, portal/blur/browser/hardware trials, merge or push under this approval.

## Contract baseline

On the approved single track, `cargo test --offline --lib headquarters` compiled and failed all three new tests before Track A. The wire defaults omitted arXiv origin and eligibility, and the HTML prefix check missed UTF-8 input.
