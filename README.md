# GraceRead

GraceRead is a local-first desktop reader for research papers and technical documents. The current V1 build opens **local PDFs**. See the [product specification](PROJECT.md) and [implementation status](TASKS.md) for the full roadmap.

## Run on Arch Linux with KDE Plasma Wayland

Use Node.js 22, Rust stable, the [Tauri 2 Linux prerequisites](https://v2.tauri.app/start/prerequisites/), ALSA development files and the Arch `poppler` package. The PDF reader invokes the system’s `pdfinfo`, `pdftotext` and `pdftoppm` directly.

```sh
npm ci
npm run tauri dev
```

Drop a PDF onto the desk or press **Ctrl+O**. Use the left and right arrows to turn pages, enter a page number and press Enter to jump, or press **Ctrl+F** to find a phrase. Select text and choose **Annotate** to highlight it or add a note. Keyboard users can annotate a search result. **Add note** anchors a note to the current page. Open **Notes** to revisit, edit or delete annotations.

Direct reading works offline without a key. For pages with little or no embedded text, **Extract with Sarvam Vision** is a separate, optional action that sends that page to Sarvam and may consume credits. Credential entry uses the native prompt.

Rust stores the library in `$XDG_DATA_HOME/com.graceread.app/v1/` (normally `~/.local/share/com.graceread.app/v1/`). Keep the database and source directory together. This generation leaves the old browser library untouched. Import a PDF again to restore a missing local copy.

See [desktop checks](tests/README.md) for the isolated test procedure.
