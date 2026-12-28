# T05 · Headquarters checkpoint

[Brief](../t05-brief.md) · 2026-12-28 · Waiting for owner review

WebKitGTK rendered the [test entry](../../tests/headquarters.tsx) on isolated virtual KWin Wayland at 1240 × 820. The captions are outside the captured viewport. Titles, positions and examples are fixture inputs. The SVG follows the first expression in Olah’s Computational Graphs section. Production has no seeded library, editions or discoveries.

| | |
| --- | --- |
| [Desk and archive](desk.png) | [Focus and metadata](focus.png) |
| [Add](add.png) | [Drop](drop.png) |
| [Empty Desk](empty.png) | [Empty Kept](kept.png) |
| [Library](library.png) | [Test-only SVG and discovery](examples.png) |

## Evidence

- Contract commit `601efe2` recorded three intended failures. Rust tip `005ecfe` passed formatting, strict all-target Clippy and 42 tests with 8 ignored. Existing bitmap rejection test unchanged. All three linear formats restored indexed quotes with punctuation and saved position.
- Offline harness at `005ecfe` passed 12 fixtures with zero IP attempts and zero provider calls. All 11 evaluation unit tests passed. Existing PDF glyph warnings remain.
- Production build and strict separate fixture typecheck passed. No dependency or schema changes.
- `python3 tests/direct-desktop.py --headquarters` launched the built frontend with Tauri in an isolated profile and restarted it. Both runs passed the socket guard. Synthetic file-input and drop events covered .pdf, .epub, .md, .markdown, .html and .htm. Verified deduplication, archive/library counts, focus reveal, URL guidance, Kept and the session transparency control. No forced WebKit driver flags.
- This checkpoint ends at reader handoff. The old reader still requests a bitmap for all formats. Text rendering, selection, highlights, PDF-only scan UI, the full desktop matrix and one final AppImage attempt remain for checkpoint 2 and final verification. OS chooser interaction, physical drag and assistive technology remain unverified. The virtual session lacked AT-SPI.
