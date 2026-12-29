# T08 · Offline integration review

`VERIFIED_CODE_SHA=3872b48f529d339169256d9db2a1d1a70d6106f2`
`feat/t08-integration` · Arch Linux, KDE KWin Wayland · 29 December 2026 IST

[Open the annotated walkthrough locally](review.html) to toggle numbered markers over the original Spectacle PNGs. The captures below also link directly to each state. Owner review is pending.

## Gate record

| Gate | Observed result |
| --- | --- |
| `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings` | Both passed |
| `cargo test --locked` | 200 passed, 0 failed, 8 ignored |
| `npm run build` | TypeScript and Vite passed, 43 modules |
| Python unittest discovery | 11/11 evaluation contracts and 4/4 T07 fixtures |
| `python3 tests/evaluation/run.py` | Manifest 2026-12-28.2, 12 passed, 0 failed, 0 blocked. Socket-denial positive control passed, 0 IP attempts, 0 provider requests |
| `python3 tests/direct-desktop.py` | 4/4 Direct cases with restart and 3/3 chapter launches passed |
| `python3 tests/direct-desktop.py --headquarters` | 2/2 launches passed, including restart |
| `python3 tests/direct-desktop.py --composition-preview` | 1/1 WebKit preview with mock IPC, 5 loopback calls |

The [desktop harness](../../tests/direct-desktop.py) serves built assets to the Tauri dev binary in disposable profiles. The chapter flow uses [scripted responses](../../src-tauri/src/composition/pipeline/desktop.rs) inside a loopback-only namespace. The verifier, topology renderer, IPC, keyring status, SQLite writes and restarts are native. No live Sarvam calls or credits were used. The harness traces attempted IP connections and datagrams across the application process tree and allows only its loopback server.

Each Direct case included 93 seconds idle plus restart, with a disposable key present or absent on both host and loopback-only networks. Each recorded 14 + 10 loopback calls. Chapter start, resume and keyless reopening recorded 7 + 13 + 5. Headquarters recorded 17 + 5. All 13 native launches and the separate preview recorded zero external socket attempts.

An earlier run ended by signal during idle. Another failed the PDF zoom assertion on restart. The final run waits for a visible, decoded PDF and the search jump before measuring. The reader skips invisible or zero-size sheets when capturing zoom geometry. The original 0.003 normalized vertical tolerance is unchanged. All results above are from the revised commit.

## What the checks establish

- The [frozen client](../../src/direct/editions.ts) is unchanged. [Rust validation](../../src-tauri/src/library/editions/validation.rs) covers finite offsets in [0, 1], unique known expansions, exclusive selection and membership. The [save path](../../src-tauri/src/library/editions/state.rs) validates the incremented revision. A 16,384-byte revision 9 would become 16,385 bytes at revision 10. The regression rejects that write and reads back revision 9.
- The [native flow](../../tests/direct-flow.js) cancels a job, restarts at a committed checkpoint, explicitly resumes, then composes again under a fresh grant. It checks schema 5 and integrity across restarts. Edition 1 retains edge 0, expanded detail and snoozed guidance. Edition 2 retains Streams with guidance on. Both reopen after removing the isolated key. The harness blocks uninvited starts and Direct position writes from the edition.
- The last beat adds Reservoirs through its visual. Only edge 1 is eligible, and Rust returns index 1 after saving. The middle beat excludes Reservoirs and that edge. Keyboard advance, reverse, direct jump and reverse scroll agree on the middle beat’s SVG and stage text. A 360-frame scroll sequence exercises rapid changes. Prose selects Rain, the edge selects “feeds” in prose, and Reset view clears both.
- An isolated SQLite trigger aborts an update. Retry after removing the trigger commits the change. Altered IPC arguments produce real invalid and missing errors. A second save produces a stale revision conflict. All four failures keep the publication open with both recovery controls. Leaving without saving preserves the committed preference.
- The separate mock preview exercises 180 scroll frames, write coalescing, delayed figures, resize, nonzero offset restoration, unsafe SVG fallback and a commentary hypothesis. The native test checks reduced motion at 120 ms. Scripted keyboard events and focus assertions cover selected interactions.

## Legibility

### 1 · Desk

![Desk showing the saved River systems topology](desk.png)

The title and drawing remain separate at rest. [Keyboard focus](plate.png) reveals metadata and actions. The small plate labels are difficult to read at thumbnail scale, especially where the line crosses “feeds”. The full stage below separates the label from the arrow.

### 2 · Direct Reader

![Outline beside Catchments with the page and zoom groups below](direct.png)

The drawer marks Catchments with both Current and a rule. The bottom divider separates page navigation from zoom. On the longer appendix, zoom-in kept the tracked word within 2 CSS pixels of its previous vertical position. Reset returned to 100% within the test’s 36-pixel tolerance.

### 3 · Edition Reader

![Beat one with feeds selected in prose and in the reconstruction](edition.png)

The reading column shows Show detail, origin, status and the citation together. The outlined edge and solid underline identify the same relationship. All three nodes remain visible during selection at this size. The closed beat selector truncates its prose preview. The inspection area scrolls independently.

### 4 · Evidence and return

![Read-only section two with the exact seven-word range highlighted](source.png)

![Expanded claim and focused citation after returning to beat one](returned.png)

The source opens with Back to edition focused. Both Escape and Back restore the citation focus, scroll position, beat, selected edge and expanded detail. The Direct record stays at page 3, offset 0, with the note “Direct only”.

## Factual fidelity

The synthetic Catchments sentence says “Rain feeds streams and streams supply reservoirs.” The two directed links preserve the subjects and objects. The read-only highlight covers word indices [1, 8), displayed as words 2–8. It excludes the heading. The stage identifies a conceptual reconstruction. “Source” gives provenance and “asserted” gives status. Verifying the graph does not establish the assertion experimentally.

The five papers and cached essay passed local extraction and anchor checks. Nine replacement characters and seven words without usable boxes remain. Olah browser capture and overlay await T11. The scripted chapter and structural fixtures leave generated-edition accuracy on public and held-out material open.

## Remaining review

The owner’s uninterrupted 30-minute reading check, AT-SPI accessibility review, packaged AppImage and two-stage pre-merge audit remain open. The desktop logged accessibility bus warnings. The [separate live checks](../../TASKS.md#t07-composition-and-verification) for T06 credentials/OCR and T07 composition each require explicit opt-in and enforceable cost limits. No live quality, latency or billing conclusions follow from this run.
