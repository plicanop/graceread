# T07 · Branch results and deferrals

Branch-local record for `feat/t07-integration` at tip `2eac6f808b44a4e473ebfe1289096ae6bbe6b448`. No code or test changes are included in this record.

## Track A — `c792b4c`

Scope and authority, bounded six-pass composition pipeline, Sarvam 105B transport and the T06 concurrency cases (separate-process simultaneous starts and credential replacement during an in-flight status read).

Observed on the track branch:

- `cargo fmt --check`: pass.
- `cargo clippy --locked --all-targets -- -D warnings`: pass.
- `cargo test --locked jobs::`: 74 passed.
- `cargo test --locked composition::pipeline::`: 12 passed.
- `cargo test --locked sarvam::composition::`: 4 passed.

**Revision binding deferral.** The frozen `DocumentInfo`/`GrantBinding` seam has no document revision field, so revision is not separately bound. `document_id` is the immutable content digest, and revision remains available through that digest per [docs/t07-brief.md:18](t07-brief.md) and [DECISIONS.md:103](../DECISIONS.md).

## Track B — `43b08c0`

SQLite schema 4 migration and durability, journal/checkpoint storage and immutable editions.

Observed on the track branch:

- `cargo fmt --check`: pass.
- `cargo clippy --locked --all-targets -- -D warnings`: pass.
- `cargo test --locked library::`: 53 passed, 0 failed, 1 ignored.

## Track C — `eb3814f`

Verification, trusted topology rendering and deterministic offline fixtures.

Observed on the track branch:

- `cargo fmt --check`: pass.
- `cargo clippy --locked --all-targets -- -D warnings`: pass.
- `cargo test --locked composition::`: 20 passed.
- `python3 -m unittest discover -s tests/evaluation/t07 -v`: 4/4 passed.

## Integrated tip — `2eac6f8`

Observed on `feat/t07-integration`:

- `cargo fmt --check`: pass.
- `cargo clippy --locked --all-targets -- -D warnings`: pass.
- `cargo test --locked`: 181 passed, 0 failed, 8 ignored.
- `npm run build`: pass.
- `python3 -m unittest discover -s tests/evaluation -v`: 11 contract tests passed.
- `python3 -m unittest discover -s tests/evaluation/t07 -v`: 4/4 passed.
- `python3 tests/evaluation/run.py`: 12 pass, 0 fail, 0 blocked, 0 IP attempts, 0 provider requests.

## Deferrals and limits

- No live Sarvam calls or credits were used; no new dependencies or system packages were added; nothing was pushed or merged to `main`.
- Track C semantic support is conservative lexical entailment and may reject valid paraphrases.
- Fixtures are synthetic excerpts and do not establish live model quality, latency, price or routing; D-014 and O-02/O-03 remain open.
- Track D UI and desktop verification remain pending.
