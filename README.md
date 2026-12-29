\# GraceRead

**Local-first desktop research reader and AI-assisted study instrument for technical papers and non-literary books.**

\[\*\*Live Interactive Web Demo\*\*\]([https://graceread.netlify.app/](https://graceread.netlify.app/)) · \[\*\*Download Linux AppImage (v1.0.0)\*\*\]([https://github.com/plicanop/graceread/releases/tag/v1.0.0](https://github.com/plicanop/graceread/releases/tag/v1.0.0))

\---

\## What It Does

\- **Technical Document Reader** — Local PDF, EPUB, Markdown, and HTML library with continuous scroll, double-page spread, Okular-style 3-column Overview (`Ctrl + ScrollWheel` zoom), custom zoom presets, freely movable/resizable multi-page pinning, full-screen Instant Draw annotations, bookmarks, jump history, reading ruler, and customizable Desk categories.

\- **Interactive Editions (Sarvam AI)** — Transforms dense technical PDFs into structured, beat-by-beat editorial publications with synchronized interactive SVG concept diagrams, progressive evidence depth, and clickable **Source Aperture** verification pinned to exact source pages and word ranges.

\- **Multilingual Beat Narration** — Streams beat-by-beat spoken audio inside publications across 11 Indian languages with instant barge-in.

\- **Sketch Critique** — 3-step active recall (`Your Sketch → Critique Overlay → Clean Reconstruction`) comparing user-drawn mental models against verified edition blueprints without mutating published editions.

\- **Kept Workspace (Excalidraw)** — Full offline `@excalidraw/excalidraw` spatial canvas with local persistence and provenance-linked Keep Cards (`Open source beat ↗`) that jump directly back to the exact edition beat or source passage.

\- **Local-First Architecture** — Zero unsolicited background network requests; documents, reading state, annotations, and canvases stay on disk in SQLite + local JSON, and API keys are stored strictly in the OS keyring.

\---

\## Sarvam AI Stack

| Capability | Sarvam Product / Model | Endpoint |

|---|---|---|

| Interactive Edition Composition & Concept Topology | **Sarvam Token Factory** (`deepseekv4.1-flash-1214`, fallback `sarvam-105b`) | ``POST ``[`https://api.sarvam.ai/v2/chat/completions`](https://api.sarvam.ai/v2/chat/completions`) |

| Multilingual Beat Narration (11 languages: `en-IN`, `hi-IN`, `gu-IN`, `ta-IN`, `te-IN`, `bn-IN`, `mr-IN`, `kn-IN`, `ml-IN`, `pa-IN`, `od-IN`) | **Sarvam Bulbul TTS** (`bulbul:v3` / `bulbul:v2`) | ``POST ``[`https://api.sarvam.ai/text-to-speech`](https://api.sarvam.ai/text-to-speech`) |

No API keys are bundled in this repository. To run live AI composition or narration in the desktop app, open **Settings** (`⚙`) inside GraceRead and save your Sarvam API key to the local system keyring.

\---

\## Tech Stack

\- **Desktop & Core Engine:** Tauri 2, Rust, SQLite, Poppler (`pdftoppm`)

\- **Frontend & Canvas:** React 19, TypeScript, Vite, `@excalidraw/excalidraw` (100% offline bundled assets)

\### Repository Layout

\`\`\`text

src/direct/              # Desk, Library, Research Reader, Editorial Publication, Voice, Critique, Excalidraw Kept, Browser Demo shim

src-tauri/src/

  ├── library/           # Local SQLite store, PDF/EPUB/Markdown/HTML ingestion, page & thumbnail rendering

  ├── composition/       # Multi-pass edition pipeline, evidence/anchor verification, SVG topology renderer

  ├── sarvam/            # Strict HTTPS-allowlisted Sarvam Token Factory & Bulbul TTS clients

  ├── voice/             # Narration state machine & barge-in telemetry

  ├── critique/          # Deterministic sketch-vs-blueprint diff engine

  └── kept/              # Keep Card staging, Known Ground diffs, Excalidraw scene bridge

\`\`\`

\---

\## Running Locally

\### Prerequisites (Linux)

\- **Node.js 20+** and **npm**

\- **Rust** toolchain (`cargo`)

\- **Poppler** (`pdftoppm`) and Tauri 2 WebKitGTK system libraries

\### Desktop App (Development)

\`\`\`bash

git clone \[[https://github.com/plicanop/graceread.git\](https://github.com/plicanop/graceread.git)](https://github.com/plicanop/graceread.git](https://github.com/plicanop/graceread.git))

cd graceread

npm install

npm run tauri dev

\`\`\`

\### Interactive Web Demo (Browser-Only Preview)

\`\`\`bash

npm run build

npx vite preview

\`\`\`

When opened outside the Tauri desktop runtime, GraceRead automatically activates a client-side demo bridge pre-loaded with technical papers, an interactive Bitcoin edition, Sketch Critique, and the full Excalidraw `Kept` canvas.

\### Tests & Production Linux Build

\`\`\`bash

\# Rust test suite

(cd src-tauri && cargo test --locked)

\# TypeScript strict check

npx tsc --strict --noEmit

\# Build standalone Linux AppImage (NO_STRIP=1 recommended on Arch Linux)

NO_STRIP=1 npm run tauri build

\`\`\`
