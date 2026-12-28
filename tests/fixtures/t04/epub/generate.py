#!/usr/bin/env python3
"""Regenerate the pinned T04 EPUB fixtures.

The fixtures are committed binaries; this script documents how they were
produced and is re-runnable byte-for-byte with a fixed zip timestamp. It also
writes metadata.json with the pinned SHA-256 digests. Run from any directory:

    python3 tests/fixtures/t04/epub/generate.py
"""

from __future__ import annotations

import hashlib
import io
import json
from pathlib import Path
import zipfile

HERE = Path(__file__).resolve().parent
TIMESTAMP = (2026, 1, 1, 0, 0, 0)

TITLE = "Small Steps: Gradient Descent Notes"
IDENTIFIER = "urn:graceread:fixture:gradient-descent:1"

CONTAINER_XML = """<?xml version="1.0" encoding="utf-8"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles>
    <rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/>
  </rootfiles>
</container>
"""

OPF_XML = f"""<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="bookid" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">{IDENTIFIER}</dc:identifier>
    <dc:title>{TITLE}</dc:title>
    <dc:language>en</dc:language>
  </metadata>
  <manifest>
    <item id="conv" href="chapters/02-convergence.xhtml" media-type="application/xhtml+xml"/>
    <item id="loss" href="chapters/01-loss.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
  <spine>
    <itemref idref="loss"/>
    <itemref idref="conv"/>
  </spine>
</package>
"""

CHAPTER_ONE = """<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en">
<head>
  <title>Linear Models and Loss</title>
  <style>body { color: red; }</style>
</head>
<body>
  <h1>Linear Models and Loss</h1>
  <p>A linear model predicts a scalar target as the inner product of a feature
  vector and a weight vector. Given measured pairs, the squared error loss is
  the average of the squared gaps between predictions and observations.
  Because this loss is a convex quadratic in the weights, its gradient points
  in the direction of steepest increase, and a small step against the gradient
  lowers the loss.</p>
  <p>Choosing the step size controls how far each update travels. A small rate
  makes steady progress but needs many iterations, while a rate above the
  reciprocal of the curvature can overshoot and diverge. Table 1 summarises
  the behaviour observed on a curved quadratic valley.</p>
  <table>
    <caption>Table 1: Step sizes and their observed effect on a curved valley.</caption>
    <thead>
      <tr><th>Method</th><th>Step size</th><th>Observed effect</th></tr>
    </thead>
    <tbody>
      <tr><td>Gradient descent</td><td>0.10</td><td>Steady decrease</td></tr>
      <tr><td>Gradient descent</td><td>1.50</td><td>Divergence along the steep wall</td></tr>
      <tr><td>Momentum</td><td>0.05</td><td>Faster travel along the shallow direction</td></tr>
    </tbody>
  </table>
  <p>The update rule can be written directly from the residual vector. The loop
  below shows one training step in compact pseudocode.</p>
  <pre><code>for step in range(steps):
    residual = X @ w - y
    gradient = 2.0 * X.T @ residual / len(y)
    w = w - rate * gradient</code></pre>
</body>
</html>
"""

CHAPTER_TWO = """<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xml:lang="en">
<head>
  <title>Convergence and Step Size</title>
</head>
<body>
  <h1>Convergence and Step Size</h1>
  <p>For a positive definite quadratic, the convergence rate depends on the
  ratio between the largest and smallest curvature directions. The conditioning
  number bounds how much faster the steep direction is than the flat one.</p>
  <p>The partial derivative of the loss with respect to a weight is written as
  <math xmlns="http://www.w3.org/1998/Math/MathML" display="block">
    <mfrac>
      <mrow><mo>&#x2202;</mo><mi>L</mi></mrow>
      <mrow><mo>&#x2202;</mo><mi>w</mi></mrow>
    </mfrac>
    <mo>=</mo>
    <mfrac><mn>2</mn><mi>n</mi></mfrac>
    <msup><mi>X</mi><mi>T</mi></msup>
    <mo>(</mo><mi>X</mi><mi>w</mi><mo>-</mo><mi>y</mi><mo>)</mo>
  </math>
  and the update steps against this gradient.</p>
  <p>A momentum term accumulates a running average of past gradients, which
  damps oscillation across the steep wall while preserving progress along the
  flat direction. The scripted notice below is deliberately present in this
  test fixture so the adapter can flag it without running it.</p>
  <script type="application/javascript">window.__DO_NOT_EXTRACT__ = "script must never be executed";</script>
  <p onclick="window.__DO_NOT_EXTRACT_ATTR__ = true">Reading the prose is
  unaffected by the discarded handler.</p>
</body>
</html>
"""

MISSING_SPINE_OPF = """<?xml version="1.0" encoding="utf-8"?>
<package xmlns="http://www.idpf.org/2007/opf" unique-identifier="bookid" version="3.0">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:identifier id="bookid">urn:graceread:fixture:missing-spine:1</dc:identifier>
    <dc:title>Missing Spine Rejection Case</dc:title>
  </metadata>
  <manifest>
    <item id="only" href="chapter.xhtml" media-type="application/xhtml+xml"/>
  </manifest>
</package>
"""


def pack(path: Path, entries: list[tuple[str, str]]) -> None:
    """Write an EPUB-shaped zip with the mimetype record stored first."""
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w") as archive:
        mimetype = zipfile.ZipInfo("mimetype", date_time=TIMESTAMP)
        mimetype.compress_type = zipfile.ZIP_STORED
        archive.writestr(mimetype, "application/epub+zip")
        for name, text in entries:
            info = zipfile.ZipInfo(name, date_time=TIMESTAMP)
            info.compress_type = zipfile.ZIP_DEFLATED
            archive.writestr(info, text)
    path.write_bytes(buffer.getvalue())


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def main() -> None:
    sample = HERE / "technical-sample.epub"
    pack(
        sample,
        [
            ("META-INF/container.xml", CONTAINER_XML),
            ("OEBPS/content.opf", OPF_XML),
            # Zip order is deliberately not reading order; the spine is.
            ("OEBPS/chapters/02-convergence.xhtml", CHAPTER_TWO),
            ("OEBPS/chapters/01-loss.xhtml", CHAPTER_ONE),
        ],
    )

    corrupted = HERE / "corrupted.epub"
    # A truncated container keeps the opening PK header and mimetype bytes
    # but loses the central directory, so the archive is damaged.
    data = sample.read_bytes()
    corrupted.write_bytes(data[:96])

    missing_spine = HERE / "missing-spine.epub"
    pack(
        missing_spine,
        [
            ("META-INF/container.xml", CONTAINER_XML),
            ("OEBPS/content.opf", MISSING_SPINE_OPF),
            ("OEBPS/chapter.xhtml", "<html xmlns='http://www.w3.org/1999/xhtml'><body><p>Unused.</p></body></html>"),
        ],
    )

    metadata = {
        "epub": {
            "file": sample.name,
            "sha256": sha256(sample.read_bytes()),
            "title": TITLE,
            "identifier": IDENTIFIER,
            "spine_pages": 2,
            "chapters": ["Linear Models and Loss", "Convergence and Step Size"],
        },
        "rejections": {
            corrupted.name: sha256(corrupted.read_bytes()),
            missing_spine.name: sha256(missing_spine.read_bytes()),
        },
    }
    (HERE / "metadata.json").write_text(
        json.dumps(metadata, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    print(json.dumps(metadata, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
