# T04 — Source adapters, eligibility and the shared seam

**2026-12-28 · Coordinator design note for the T04 build.** This applies
[F01](../PROJECT.md#f01--one-document-model) through
[F03](../PROJECT.md#f03--eligibility-and-preparation) and
[D-004](../DECISIONS.md#d-004--normalise-sources-progressively). It is the
contract the parallel adapter builders build against. The integration wiring
(store dispatch, schema, harness) is coordinator-owned and lands after the
adapter branches merge.

## Hard boundaries

- **Zero AI, zero credits.** Adapters perform no network access and no
  provider calls at any point. Import, pre-flight, triage and `Read
  Directly` stay local (D-005). The evaluation harness enforces this with
  the existing `strace` socket-denial guard extended to every new format.
- **Offline evaluation.** Every new harness fixture is committed to the
  repository or already pinned. No new public download is needed for T04.
  Any future download is an explicit gated `--live fetch`.
- **Bounded, deterministic parsing.** Every adapter is bounded in bytes,
  element counts and runtime, rejects damaged input with a useful message
  and never damages an existing library. No document-specific branches.

## The shared seam

One import path, one canonical baseline IR for every format. The seam lives
in `src-tauri/src/library/adapters/`:

| Item | Contract |
| --- | --- |
| `Format` | `Pdf` \| `Epub` \| `Markdown` \| `Html`. Determines the stored source extension and the adapter used. |
| `detect(name, bytes)` | Local sniffing only: `%PDF-` → PDF; OCF `mimetype` record → EPUB; HTML doctype/tag in the first KiB → HTML; `.md`/`.markdown` extension → Markdown. Ambiguous inputs are rejected, never guessed twice. |
| `Parsed` | `{ title, pages, eligibility, provenance }` — the same baseline `Page { words, sparse, transcription }` IR the PDF path stores today. |
| `Provenance` | Declared origin only (arXiv id/URL, EPUB identifier). Recorded separately from epistemic status (F05) and never enriched by a model at import time. |
| `Eligibility` | Deterministic triage output, below. |
| `UNLOCATED` rect | Words from linear text formats carry `[0,0,0,0]`. This is *position unknown*, never an invented location. Search, anchors, quotes and notes work on word indices exactly as for PDF. |
| `linear_words` / `is_sparse` | Shared word-splitting and the existing sparse-page heuristic (<12 alphanumeric characters) so all formats report scans or empty chapters the same way. |
| Limits | 128 MiB and 5,000 pages, shared with the PDF adapter. |

## Deterministic eligibility triage (F03)

`Eligibility { triage, chapters, observations }` is computed locally from the
parsed IR alone. No model participates.

- `triage = Full` — an independent work within the composition budget:
  total word count within the V1 compose budget and at least half the
  "pages" carry text.
- `triage = Chapters` — a longer work with cleanly separable units (EPUB
  spine documents, Markdown top-level sections). Each `Chapter` records its
  title, first page and page count. A chapter is offered only when it has
  its own heading and carries text.
- `triage = Deferred` — long or degraded works stay direct-reading with the
  reason recorded (scan-like sparse fraction, missing text, oversized).
- `observations` — a short list of honest limits found at import:
  unsupported widgets, missing assets, MathML/LaTeX not preserved as
  structure, tables linearised. These surface in the UI later; none block
  direct reading.

A page count alone never certifies suitability (D-004); the observations
field is where partial fidelity is recorded rather than hidden.

## Per-format contracts

### arXiv (`adapters/arxiv.rs` · branch `feat/t04-arxiv-adapter`)

- Identifier grammar: new-style `2605.27365`, optional `v`-suffix versions,
  legacy `math/0706123`, and the four URL forms (`/abs/…`, `/pdf/…`,
  `/pdf/<id>v<n>`, `arxiv.org/pdf/…`). Normalisation is pure string logic
  with exhaustive unit tests; malformed ids are rejected with a clear
  message, never coerced.
- Import path: an arXiv PDF is the existing pinned-PDF flow (Poppler), with
  provenance (`origin` = canonical abs URL, `revision` = `vN`) recorded
  beside the immutable source. Metadata (title) comes from the PDF itself.
- **LaTeX source bundles are out of T04 scope and documented, not
  silently dropped.** F01 prefers original structured mathematics; that is
  served during authorised enrichment (T07), not at import. The T04
  adapter records an observation when a LaTeX source exists alongside the
  PDF and preserves the immutable PDF. No `.tar.gz` extraction ships in
  T04.
- Fixtures: the four real pinned arXiv PDFs (LocateAnything, LIGO,
  Circadian, Navier–Stokes) already in the evaluation cache exercise the
  full path through the harness; identifier tests are pure-string cases.

### Technical EPUB (`adapters/epub.rs` · branch `feat/t04-epub-adapter`)

- OCF container via the pure-Rust `zip` crate (deflate through the existing
  pure-Rust `flate2`/`miniz_oxide` backend). The `mimetype` record must be
  `application/epub+zip`, uncompressed and first, or the import is
  rejected.
- Reading order is the OPF spine, never directory order. Metadata title
  and identifier come from OPF. Chapter unit = one spine document → one
  baseline "page". Long chapters stay one page (position is page +
  fractional offset).
- XHTML chapters are valid XML and parsed with the existing `roxmltree`
  dependency (bounded), not a browser engine. `script`, `style` and event
  attributes are discarded; embedded video/audio/scripted widgets become
  `observations`, never executed or faked.
- MathML present in the chapter is preserved in the immutable source file;
  the baseline word index records an observation that math is not yet
  structured. Tables are linearised in document order with an observation.
- Fixtures: a small genuine technical EPUB (two chapters, a table, a code
  block, MathML fragment, one scripted widget to be flagged) committed
  under `tests/fixtures/t04/` with a pinned digest, plus damaged-container
  and missing-spine rejection cases.

### Markdown (`adapters/markdown.rs` · branch `feat/t04-markdown-web-adapter`)

- CommonMark via `pulldown-cmark` (maintained, pure Rust, MIT). Top-level
  headings split the document into baseline pages; a leading preamble
  before the first heading is its own page.
- Code fences and inline code become ordinary words (monospace is a
  rendering concern). Tables are linearised. `$…$`/`$$…$$` math survives
  as literal text with an observation that it is not yet structured.
- Fixtures: a real committed technical Markdown document with code, a
  table and math, pinned by digest; plus edge cases (empty document,
  pathological nesting) for bounded behaviour.

### Clean static web essays (`adapters/web.rs` · same branch)

- HTML via `scraper`/html5ever (the maintained, standards-correct Rust
  parser; MIT). Reading order is document order. `script`, `style`,
  `noscript`, `iframe` and interactive widget markup are stripped and
  recorded as observations.
- **Structured math is preserved, not discarded:** content of
  `<script type="math/tex">` (and similar MathJax forms) is extracted as
  inline math words. This is exactly what Olah's essay uses.
- The import unit for T04 is a **pinned, offline static HTML snapshot**
  (the already-cached `olah.html`). Documented limits: no JS execution, no
  live network assets, no interactive diagrams. Inline SVG is preserved as
  source; remote images are recorded as missing-assets observations.
  Live URL fetch and the browser overlay stay in T11; nothing in this
  adapter fetches.
- Fixtures: the real pinned Olah essay (digest `6e448941…`) through the
  harness; the section anchors (`computational-graphs`,
  `factoring-paths`, `conclusion`) must resolve in order.

## Integration status and recorded deferrals

**2026-12-28 · After the adapter builds merged.** All four adapters are wired
into one import path; the store migrated to schema 2 with per-document
`format`, `origin`, `revision` and `eligibility` columns. The harness runs the
real adapters for every format with the same zero-network strace guard, and
the pinned Olah essay passes its static-snapshot checks with the
browser-capture half recorded as pending T11.

**Deferred to T05 (headquarters and the reading surface), by scope lock:**

- The desk's file chooser still accepts PDFs only; the multi-format chooser,
  drag/drop and URL import UI land with headquarters.
- `render_page` has no bitmap rendering for EPUB, Markdown or HTML sources.
  Those formats keep their full word index, search, notes and position; the
  command returns an explicit "no page rendering yet" error rather than a
  misleading PDF failure, and the T05 reader presents their text directly.
- Non-PDF direct reading is therefore Rust-verified but not yet user-visible;
  the task register records this as the open T04→T05 handoff.

LaTeX source-bundle import (arXiv `.tar.gz`) stays deferred to authorised
enrichment, as recorded above.

## Evaluation wiring (coordinator, step 3)

- `tests/evaluation/run.py`: the `olah` row gains real `html_adapter`
  checks (ingest, section order, word index, anchor resolution, zero
  network) while `overlay` stays blocked pending T11. The 8 green T02
  fixtures must stay green unchanged.
- New committed fixtures join the manifest with pinned digests, reference
  word counts and human-review uncertainty notes. Expectations are pinned
  once, from a documented measurement pass, never auto-regenerated from
  the implementation under test.

## Poppler portability evaluation plan (feeds T13)

Read-only, local measurements only — no T01 rework, no new system package:

1. `ldd` on `/usr/bin/{pdfinfo,pdftotext,pdftoppm,pdfunite}` — the concrete
   shared-library closure a clean host lacks.
2. `poppler-data` / CMap relevance: T02 observed 9 replacement characters
   (LIGO 3, Circadian 2, Navier–Stokes 4). Determine whether those glyphs
   are CMap-referenced (bundled-data problem) or genuinely unmapped font
   glyphs (parser problem), and whether `poppler-data` would clear them.
3. Bundling cost: installed size of `poppler` + `poppler-data`, AppImage
   packaging implications, and the GPL-2.0-or-later redistribution note
   versus the application's licence.
4. Trade-offs versus self-contained alternatives: PDFium (Apache-2.0/BSD,
   large, binding maturity), MuPDF (AGPL — likely disqualifying), pure-Rust
   `pdf` (immature for text extraction fidelity). A concrete recommendation
   lands in the integration report for T13.
