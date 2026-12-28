# T04 Poppler portability evaluation

**2026-12-28 · Read-only local analysis for the T13 bundling decision.**
No T01 rework was done and no system package was installed. Measured on
this host: Poppler 26.12.0-1, poppler-data 0.4.12-2.

## 1. What a clean host lacks (`ldd` closure)

`/usr/bin/{pdfinfo,pdftotext,pdftoppm,pdfunite}` all link the same core:
`libpoppler.so.167` plus `libfreetype`, `libfontconfig`, `libjpeg`,
`libopenjp2`, `liblcms2`, `libpng`, `libtiff`, `harfbuzz`,
`fontconfig`, and — through Arch's build configuration only —
`libcurl`, `libgpgme`/`gpgmepp` and `nss`/`nspr`/`smime` (signature
verification features GraceRead never exercises). The curl/nss/gpgme
strand drags in roughly 25 transitive libraries (openssl, nghttp2/3,
krb5, idn2, …) that a minimal Poppler build does not need.

Installed sizes (pacman): `poppler` 6.87 MiB, `poppler-data` 12.34 MiB.
The non-overlapping closure beyond a typical Tauri GTK/WebKit AppImage
runtime is dominated by `openjpeg2` (13.4 MiB) plus `nss`/`nspr`
(~6.2 MiB) and `gpgmepp` (~0.6 MiB).

## 2. The T02 unmapped glyphs are not a poppler-data problem

T02 recorded 9 replacement characters (LIGO 3, Circadian 2,
Navier–Stokes 4) and 7 words without usable boxes (Navier–Stokes).
`pdffonts` on all three PDFs shows exclusively **embedded** Type 1C
(CFF) fonts — TeX-produced CMR/CMMI/CMSY and AdvOT families with
WinAnsi, Builtin or Custom encodings, all `emb yes`. The single CID font
(Navier–Stokes `NimbusRoman-Regular`, Identity-H) is also embedded.
No font in any of the five papers depends on an external CMap.

Conclusion: the 9 replacement characters come from per-font TeX
encoding artifacts (Poppler emitting raw glyph codes forbidden by XML
1.0), which `src-tauri/src/library/pdf.rs` already marks as U+FFFD while
keeping the word, box and original bytes. **Bundling poppler-data would
not clear them**; poppler-data remains worth bundling for general CJK
PDF support on a clean host, but it is not a fix for our benchmark
fidelity findings.

## 3. Bundling cost and licence

- Arch binaries as-is (`poppler` + `poppler-data` + unique closure):
  roughly **40–50 MiB** of AppImage delta, mostly because Arch's build
  links nss/gpgme/curl.
- A custom minimal Poppler build (`-DENABLE_NSS3=OFF -DENABLE_GPGME=OFF
  -DENABLE_LIBCURL=OFF`, utils only, shared `libpoppler`): realistically
  **~25–30 MiB** including poppler-data, since freetype/harfbuzz/
  fontconfig/png/zlib/lcms2 already ship inside the Tauri GTK stack.
- Licence: Poppler is GPL-2.0-or-later (tools) with MIT/BSD-licensed
  parts; poppler-data is GPL-2.0-or-later OR BSD-3-Clause. Bundling
  GPL-2.0+ binaries alongside the application is compatible with the
  app remaining distributable, provided source availability is offered
  for the GPL components. GraceRead's own licence is still undecided —
  confirm before release that the GPL component notice and
  source-offer path are wired into the About/licence UI and release
  artifacts.

## 4. Self-contained alternatives

| Option | Verdict |
| --- | --- |
| PDFium (Apache-2.0/BSD) | Self-contained single ~25–40 MiB binary per platform; `pdfium-render` bindings exist but binding maturity and extraction-fidelity parity with Poppler's `-bbox-layout` output are unproven for our word-rectangle contract. Would replace a maintained distro dependency with a vendored engine we must update for security. |
| MuPDF | AGPL-3.0 — would force AGPL obligations onto the whole application distribution. **Disqualifying** unless the owner deliberately relicences the app AGPL. |
| Pure-Rust `pdf` crate | Text extraction fidelity is far short of Poppler for our per-word rectangle contract; not a V1 candidate. |
| PDF.js | Moves parsing into the webview and re-implements Rust-owned state boundaries in JavaScript. Contradicts the V1 architecture. |

## 5. Recommendation for T13

**Bundle a minimal custom-built Poppler (utils + `libpoppler`) with
`poppler-data` inside the AppImage, and keep the host-poppler path as
the development fallback.** Concretely, for T13:

1. Build `poppler-utils` from a pinned release with signature/curl
   features off; ship `pdfinfo`, `pdftotext`, `pdftoppm`, `pdfunite`,
   `libpoppler` and the non-overlapping closure (openjpeg2, poppler-data)
   into the AppImage's `usr/`.
2. Keep the existing `/usr/bin` invocation path (with `LD_LIBRARY_PATH`
   scrubbing, as `pdf.rs` already does) but resolve the tool directory
   from the AppImage mount instead of a hardcoded `/usr/bin` — a small,
   isolated T13 change behind the existing Rust interface.
3. Add the T13 release-gate check the task register already requires:
   verify import, search and rendering on a clean host/container
   without Poppler installed.
4. Record the GPL-2.0+ component notice and source-offer in the release
   artifacts once the app licence is settled.

Estimated effort is small and preserves the T01/T02 extraction contract
verbatim, including the U+FFFD glyph policy and the strace-guarded
zero-network behaviour. PDFium stays the recorded fallback if a bundling
problem appears late, at the cost of re-validating every T02 anchor
against a new engine.
