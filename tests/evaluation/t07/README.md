# T07 Track C — deterministic verification and topology fixtures

This directory owns the offline, deterministic evidence for verification and
trusted SVG topology. It does not modify the frozen `tests/evaluation/run.py`
or manifest; all runtime checks for this track run through the owned Rust
modules (`composition::verification`, `composition::topology`) and this
directory's fixture validation test.

## Files

- `fixtures.json` — versioned synthetic source excerpts, explicit immutable-IR
  anchors, baseline and multi-pass blueprints, one held-out unfamiliar work and
  16 adversarial candidates. It is test-only data. Production modules contain
  no benchmark IDs, titles or paper-specific branches.
- `generate_fixtures.py` — deterministic authoring helper that computes word
  ranges and exact quotes from the synthetic excerpts and writes
  `fixtures.json`. Re-running it reproduces the committed file.
- `test_fixtures.py` — stdlib-only offline validation of fixture schema,
  evidence ranges/quotes, references, cycles, adversarial coverage and absence
  of benchmark recognition in production modules.

Run both offline checks from the repository root:

```sh
python3 tests/evaluation/t07/generate_fixtures.py
git diff --exit-code -- tests/evaluation/t07/fixtures.json
python3 -m unittest discover -s tests/evaluation/t07 -v
```

No provider calls, credentials, downloads or system packages are involved.

## Covered fixtures

| Fixture | Baseline error | Multi-pass claims | Cyclic edges | Multi-pass statuses |
| --- | --- | ---: | ---: | --- |
| Bitcoin | `unsupported` | 1 | 0 | asserted |
| LocateAnything v2 | `unsupported` | 2 | 0 | asserted |
| LIGO GW150914 | `status` | 2 | 0 | demonstrated, asserted |
| Robust Circadian Clocks | `unsupported` | 2 | 2 | asserted, inference |
| Navier–Stokes lost in translation | `unsupported` | 2 | 0 | demonstrated, interpretation |
| Olah — Calculus on Computational Graphs | `unsupported` | 2 | 0 | asserted, asserted |
| Held-out: fermentation buffer capacity (unfamiliar) | `unsupported` | 2 | 0 | asserted, hypothesis |

Adversarial cases cover unknown nested fields, wrong schema versions (raw and
typed), duplicate node/edge IDs, dangling edge/claim references, invalid word
ranges, fabricated quotes, contradiction with an exact quote, unjustified
certainty via hedge and commentary origin, executable prose/labels and external
resource captions. The Rust tests additionally cover oversized budget inputs.

## Regressions covered

- Frozen `composition::tests` base failures now pass:
  `accepts_supported_blueprint_and_rejects_unknown_fields`,
  `rejects_fabricated_quote`, `rejects_contradiction_even_with_exact_quote`,
  `rejects_dangling_edge`, `rejects_executable_prose`.
- Verification is read-only and preserves all epistemic statuses; it rejects
  unjustified certainty, duplicate IDs, dangling references, invalid ranges,
  markup/scripts/external loads, empty required fields and over-budget data.
- Topology preserves cycles, edge direction (arrow markers and data
  attributes), labels, parallel edges and uncertainty styles; escapes hostile
  labels; excludes external resources; reports accuracy and legibility
  separately and deterministically.
- Fallback ordering is tested: verified source figure, then simpler verified
  view, then verified text span, then explicit unresolved gap with claim/visual
  IDs recorded.

## Observed results on this branch

- `cargo fmt --check`: pass.
- `cargo clippy --locked --all-targets -- -D warnings`: pass.
- `cargo test --locked composition::`: 20 passed, 0 failed (5 frozen base
  contract tests plus 15 Track C tests).
- `python3 -m unittest discover -s tests/evaluation/t07 -v`: 4 passed.

## Unsupported cases and limits (including D-014 comparison limits)

- The deterministic semantic-support check is conservative lexical entailment
  over stemmed content tokens, negation parity and a small contradiction list.
  It rejects unsupported and contradictory statements without a model, but it
  can reject legitimate paraphrases that use unseen synonyms or idioms. Live
  model evaluation remains required for natural-language coverage.
- Fixtures use short synthetic excerpts rather than the full downloaded
  benchmark PDFs; they verify contracts and failure paths, not extraction
  fidelity of the full papers (that remains in the T02/T04 harness).
- Accuracy and legibility are separate deterministic checks over the rendered
  SVG and its geometry heuristics (overlap, clipping, viewport bounds and font
  size). They do not replace human visual review of diagrams or of the
  source-first fallback in the desktop UI.
- Baseline versus multi-pass fixtures are deterministic shape/support
  comparisons only. They do **not** measure live model quality, latency, token
  cost, routing preference or human comprehension; D-014 and O-02/O-03 remain
  open. Any live provider comparison requires separate approval, real provider
  results and sanitised run metadata.
- On the integrated branch all active tests pass, including the previously
  failing jobs, editions and publication base tests.
