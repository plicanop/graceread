# T06 · Offline desktop review

Verified code **`c88c9ac37ab9b79c05455cdc6c625d1e2c64de79`** on `feat/t06-integration`, 29 December 2026 IST. The following evidence commit changes only `docs/t06-review/`. No dependency or system package changes, live Sarvam calls, credits, merge or push.

## Targeted audit of main through `844a1b9`

- The frozen base file matches `262c3e9`. The runner lists five named base tests and 36 Track C tests, all passing. Eight separately named base tests could not be substantiated. Track C keeps binding and replay checks, tests the stored chapter range offline and expects unsupported chapter IPC to fail closed. It separates test and submission key assertions but no longer records keys on status or results reads.
- [Policy](../../src-tauri/src/jobs/policy.rs) consumes expiring, window-bound grants in memory. Chapter reads use checked, nonoverlapping stored ranges and a word budget. No chapter dispatch exists. [Job IPC](../../src/direct/jobs.ts) matches commands and events. Issued previews always carry `mayCost: true`.
- Rust fixes cover raw storage errors (`2df62fc`), dormant versus running jobs (`ed9703e`), stale OCR credentials and pending retrieval notifications (`54c767d`), and first-access recovery (`c88c9ac`). Before recovery was wired, a real restart left an interrupted send unresolved. The desktop harness now selects the scan by format and page count after a title assumption failed.

## Gate results

| Command | Observed result |
| --- | --- |
| `cd src-tauri && cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked` | Clean format and lint, 128 passed, 0 failed, 8 ignored |
| `cd src-tauri && DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null cargo test --locked --lib sarvam::credentials::tests::unavailable_keyring_fails_closed -- --exact --ignored` | 1 passed with the Secret Service unavailable |
| `npm run build` | TypeScript and Vite passed, 31 modules |
| `python3 -m unittest discover -s tests/evaluation -v` | 11 passed |
| `python3 tests/evaluation/run.py` | Manifest 2026-12-28.2, 12 passed, 0 failed, 0 blocked, 0 IP attempts, 0 provider requests |
| `python3 tests/direct-desktop.py --headquarters` | Passed import and restart, 17 + 5 loopback calls, 0 external attempts |
| `python3 tests/direct-desktop.py` | 4/4 cases passed including one isolated rerun, 0 external attempts |

The evaluation retains nine replacement characters across three PDFs and seven words without usable boxes in Navier–Stokes. The Olah offline snapshot passed. Live retrieval and browser capture remain deferred.

## Desktop evidence

Arch Linux x86-64, virtual KWin Wayland at 1360 × 940, Tauri dev with built assets, isolated app IDs and data directories. The trace follows child processes and allows only the exact loopback harness endpoint. Each matrix cell includes a 93-second idle and a separate restart.

| Keyring | Network | First launch + restart loopback calls | External attempts |
| --- | --- | --- | --- |
| Missing | Host | 14 + 10 | 0 |
| Missing | Loopback only | 14 + 10 | 0 |
| Present | Host | 16 + 11 | 0 |
| Present | Loopback only | 16 + 11 | 0 |

Three cases passed in sequence. The virtual compositor exited during the fourth. Only that case was relaunched on a fresh virtual display using the same binary and full idle interval.

- **Native checks** covered four formats, notes, search, focus, reduced motion, solid fallback, disabled composition, offline URL handling, save failure and retry/discard, restart and integrity. Key presence, both previews, SQLite listing, interrupted-send recovery and cancellation used Rust. AT-SPI registry warnings remain.
- **Injected UI cases** covered locked status, prompt cancellation, a rejected Resume, OCR dispatch, events and transcription refresh. The server blocks unexpected dispatch and credential mutations. Native prompt entry, an actual locked desktop, paid transport, billing and AppImage remain unverified. Local cancellation cannot recall a sent request.

## Annotated captures

### A · Settings

![Settings with an isolated saved entry](settings.png)

**Centre** — The keyring confirms presence only. Replace and Remove are local. The separate credit-labelled button opens a review.

### B · Reader

![OCR preview for a rasterised IJS page](preview.png)

**Above the source** — The Rust preview resolves page 1. Only Send page confirms the image and credit scope. The generated PDF title comes from ImageMagick.

### C · On the Desk

![Recovery and cancellation controls for seeded journal rows](activity.png)

**Middle row** — The interrupted test warns of a possible charge and offers no replay. **Bottom row** — Only the dormant acknowledged OCR offers Resume. The wire payload exposes no handle for uncertain jobs, so all uncertain rows withhold Resume.

## Decision cases before any paid run

**26/28 (92.9%)** in this scenario inventory, based on named offline Rust tests. No line or branch coverage measured. Permission and integrity sign-off remains open pending cases 27–28 and independent review.

| Numbers | Cases in order | Suite |
| --- | --- | --- |
| 1–6 | Unknown input rejection, unsupported IPC, window and target binding, expiry and replay, stored chapter isolation, sparse page eligibility | policy, base and contract |
| 7–12 | Missing key, locked store, malformed key, cancelled prompt, replacement before dispatch, removal after acknowledgement | contract, scan and runner |
| 13–20 | Duplicate active target, journal failure before POST, lost acknowledgement, failed ID write, restart without replay, known ID retrieval, missing ID refusal, cancellation against late writes | contract, runner and library |
| 21–26 | Image type and limit, decompression bound, response cardinality and order, incomplete results, atomic transcription, sanitised errors and events | scan, library and contract |
| 27–28 | Simultaneous starts from separate desktop processes, credential replacement during an in-flight status read | Open |

## Paid verification stays paused

No live approval or rate assumption. Reconcile prior spend, confirm the uncached rate and worst-case request cost including reads, close the outstanding permission and integrity checks, and obtain explicit approval for **at most ₹20 total** from the product allocation. Stop if pricing, balance, charges or scope are unclear. Leave the separate reserve untouched.

Use an approved public or consented input. These commands recreate the locally checked two-page image-only sample from the installed IJS specification. Run from the verified checkout with other GraceRead instances closed. The isolated library still uses the configured OS keyring account.

```sh
work=$(mktemp -d)
pdftoppm -f 1 -l 2 -scale-to 1400 -gray -png /usr/share/doc/ijs/ijs_spec.pdf "$work/page"
magick "$work"/page-*.png -compress Zip "$work/scan.pdf"
pdfinfo "$work/scan.pdf" | grep Pages
pdftotext "$work/scan.pdf" - | wc -w
printf '%s\n' "$work/scan.pdf"
XDG_DATA_HOME="$work/data" XDG_CONFIG_HOME="$work/config" XDG_CACHE_HOME="$work/cache" npm run tauri dev -- --no-watch
```

1. Confirm two pages and zero embedded words. Use Settings → Connect only if needed. Enter the key only in the native prompt. Check the starting balance.
2. Choose **Test connection · may use credits**, review the fixed prompt scope and click **Send test** once. Confirm completion and reconcile the debit before continuing.
3. Add the generated scan, choose **Read Directly**, select **page 1**, then **Extract with Sarvam Vision**. Check the page disclosure and click **Send page** once. Allow the bounded status/results reads. Verify the transcription, search, notes and reopen.
4. Stop on failure, uncertainty or unexpected debit. Never repeat a submission. Record only stage, counts, debit and remaining allocation. A dormant acknowledged OCR job may be checked only within approved read limits.
