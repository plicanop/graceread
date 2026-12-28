# T07 integrated offline review

Verified code `eaf5ecbf41995a8339bdff26272f7cdfd0c0640b` on `feat/t07-integration`, 29 December 2026 IST. The [desktop harness](../../tests/direct-desktop.py) already checked schema 4 at exit. It now checks the first launch and every chapter launch too. [Job](../../src/direct/jobs.ts) and [edition](../../src/direct/editions.ts) signatures are unchanged.

| Gate | Result |
| --- | --- |
| Rust format and locked all-target Clippy with warnings denied | Both passed |
| Locked Rust tests | 181 passed, 0 failed, 8 ignored |
| `npm run build` | TypeScript and Vite passed, 36 modules |
| Python discovery in `tests/evaluation` and `tests/evaluation/t07` | 11/11 and 4/4 |
| `python3 tests/evaluation/run.py` · manifest 2026-12-28.2 | 12 passed, 0 failed, 0 blocked, 0 IP attempts, 0 provider requests |
| `python3 tests/direct-desktop.py` | 4/4 direct cases and 3/3 chapter launches passed, 0 external attempts |
| `python3 tests/direct-desktop.py --headquarters` | Import and restart passed, 17 + 5 loopback calls, 0 external attempts |

## Desktop evidence

Arch Linux, virtual KWin Wayland at 1360 × 940, built assets in Tauri dev, isolated profiles. Each direct case includes 93 seconds idle and a restart. Tracing allowed only the exact loopback test server. With an isolated keyring entry present or absent, on both host and loopback-only networks, each direct case recorded 14 + 10 loopback calls. The chapter launches recorded 7 + 6 + 5. Schema 4 and SQLite integrity checks passed.

The [native chapter flow](../../tests/direct-flow.js) uses real Tauri IPC for previews, start, list, cancel, resume, job and progress events, snapshots and edition reads. A [debug-only scripted transport](../../src-tauri/src/composition/pipeline/desktop.rs) replaces Sarvam inside a loopback-only namespace. Every pass checks the selected page and intention and rejects neighboring sentinels. The test holds pass two after commit to allow cancellation or process exit. One job stays cancelled. The other resumes explicitly at evidence, then passes the Rust verifier and renderer. A third launch opens the single stored edition and follows its evidence back to page 2.

### 1 · Review before sending

![Compose Edition disclosure for Catchments](compose.png)

The drawer binds “Trace the flow” to Catchments on page 2. Read Directly remains available beside the credit warning.

### 2 · Incremental blueprint

![Provisional relationships under the River systems plate](blueprint.png)

Structure appeared with no edges. The dependencies event added two dashed arrows beneath the plate. The test checks that restored edges are marked separately after restart.

### 3 · Verified edition

![River systems with the saved topology](plate.png)

The right side of the plate shows the locally rendered topology. Edition 1 opens the claim with source provenance and asserted status.

## Limits and separate live opt-in

The [earlier results](../t07-results.md) still apply. Revision resolves through the immutable digest. Conservative lexical checks may reject good paraphrases. Synthetic samples leave model quality, latency, cost, cache savings, routing, D-014 and O-02/O-03 open. The local corpus retains nine replacement characters and seven words without usable boxes. Olah browser capture awaits T11. Existing T05/T06 fault injections include simulated write failures, keyring errors and OCR responses. AT-SPI warnings persisted. AppImage and assistive technology behavior remain unverified.

**No live calls or credits used.** Only after separate approval and confirmation that the provider-side spending limit or available balance caps exposure at ₹40, run once from the repository root with the native keyring configured. The runner has no rupee cap and reports no cost. Skip if the ceiling cannot be enforced.

```sh
python3 tests/evaluation/run.py --live sarvam
cat tests/evaluation/reports/sarvam.txt
```

The [fixed synthetic check](../../tests/evaluation/live.rs) allows one `sarvam-105b-conversations` request with up to 64 output tokens. It sends no document and covers only evidence classification. Check provider billing separately. Do not retry an ambiguous outcome.
