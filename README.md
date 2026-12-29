 <div align="center">

# GraceRead

**A research reader for understanding what you read, not just reading more of it.**

A local-first desktop application for technical papers and non-literary books.

<br/>

[![Live Demo](https://img.shields.io/badge/OPEN_LIVE_DEMO-graceread.netlify.app-C77B61?style=for-the-badge)](https://graceread.netlify.app/)
[![Download](https://img.shields.io/badge/DOWNLOAD-Linux_AppImage-526B57?style=for-the-badge)](https://github.com/plicanop/graceread/releases/tag/v1.0.0)
[![Releases](https://img.shields.io/badge/RELEASES-v1.0.0-343434?style=for-the-badge)](https://github.com/plicanop/graceread/releases)

<br/>

<img src="assets/graceread-desk.png" alt="GraceRead desktop application — Desk" width="100%"/>

<sub>The Desk · Your research, gathered in one place.</sub>

</div>

---

## Beyond the PDF reader

Technical material is often difficult to follow not because the reader lacks information, but because the relationships between ideas, evidence, and concepts are difficult to hold together.

GraceRead brings reading, interactive explanations, source inspection, narration, and visual note-taking into one local-first workspace.

## Inside GraceRead

| | |
|---|---|
| **Read** | A dedicated document environment for PDF, EPUB, Markdown, and HTML, with continuous scrolling, double-page reading, annotations, bookmarks, and navigation tools. |
| **Compose** | Turn technical PDFs into structured, beat-by-beat Interactive Editions with AI-generated explanations and synchronized concept diagrams. |
| **Verify** | Inspect the original source behind an explanation through Source Aperture, with references anchored to source pages and word ranges. |
| **Listen** | Narrate publications beat by beat using Sarvam Bulbul TTS, with support for 11 Indian languages and instant barge-in. |
| **Critique** | Draw your understanding of a concept and compare it against a verified reconstruction through a three-step active-recall workflow. |
| **Keep** | Collect ideas in an offline Excalidraw workspace, with provenance-linked cards that return to their original source beats. |

## Interactive Editions

One of GraceRead's central ideas is that a technical paper should be more than a sequence of pages.

Interactive Editions transform dense source material into a structured reading experience:

- Explanations organized into individual beats.
- Interactive SVG concept diagrams.
- Progressive evidence depth.
- Clickable source references.
- Source Aperture for inspecting the original material.
- Beat-by-beat multilingual narration.
- Sketch Critique for testing conceptual understanding.

AI composition and narration use Sarvam AI. The original documents remain locally stored.

## Technology

| Component | Stack |
|---|---|
| Desktop | Tauri 2 |
| Core | Rust |
| Frontend | React 19, TypeScript, Vite |
| Local storage | SQLite and local JSON |
| Document rendering | Poppler |
| Spatial canvas | Excalidraw |
| AI composition | Sarvam Token Factory |
| Speech | Sarvam Bulbul TTS |

### Sarvam integration

| Capability | Model |
|---|---|
| Interactive Edition Composition | `deepseekv4.1-flash-1214`, fallback `sarvam-105b` |
| Multilingual Narration | `bulbul:v3` / `bulbul:v2` |

Supported narration languages: `en-IN`, `hi-IN`, `gu-IN`, `ta-IN`, `te-IN`, `bn-IN`, `mr-IN`, `kn-IN`, `ml-IN`, `pa-IN`, `od-IN`.

No API keys are bundled with the repository. Configure your Sarvam API key through GraceRead Settings. Keys are stored in the operating system keyring.

## Local-first by design

GraceRead is designed around local ownership of your research workspace.

- Documents and reading state stay on disk.
- Annotations and canvases persist locally.
- SQLite and local JSON handle application data.
- API credentials are stored in the OS keyring.
- No unsolicited background network requests.

Live AI composition and narration require an internet connection and a configured Sarvam API key. Core document reading does not.

---

## Run locally

### Requirements

Linux development environment:

- Node.js 20+
- npm
- Rust toolchain (`cargo`)
- Poppler (`pdftoppm`)
- Tauri 2 WebKitGTK system libraries

### Development

```bash
git clone https://github.com/plicanop/graceread.git
cd graceread
npm install
npm run tauri dev
```

### Browser demo

```bash
npm run build
npx vite preview
```

Outside the Tauri runtime, GraceRead activates a client-side demo bridge with preloaded technical papers, an interactive Bitcoin edition, Sketch Critique, and the Kept canvas.

### Tests

```bash
(cd src-tauri && cargo test --locked)
npx tsc --strict --noEmit
```

### Linux AppImage

```bash
NO_STRIP=1 npm run tauri build
```

`NO_STRIP=1` is recommended on Arch Linux.

---

<div align="center">

**GraceRead**

*Read. Understand. Connect.*

[Live Demo](https://graceread.netlify.app/) · [Download](https://github.com/plicanop/graceread/releases) · [Report an Issue](https://github.com/plicanop/graceread/issues)

</div>
