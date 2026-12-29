# T08 foundation integration notes

Branch-local integration of the T09, T10 and T12 pure-Rust foundations onto
`feat/t08-integration`.

## Wired contracts

- `src-tauri/src/kept_commands.rs` persists the Kept ledger and Excalidraw scene
  atomically in `<library_root>/kept_workspace.json` using a temporary file and
  rename. SQLite schema 5 is unchanged. Card commits enforce the three-candidate
  limit, explicit selection and Known Ground conflicts; selected items project
  into the scene with `customData` provenance links (`gracereadKeptId`,
  `documentId`, `editionId`, `beatId`, `epistemicStatus`). Scene saves use the
  foundation's optimistic revision check.
- `src-tauri/src/voice_commands.rs` manages one in-memory `Mutex<VoiceSession>`
  and exposes narration, barge-in, amplitude and stop commands. It performs no
  live provider or audio-device calls.
- `src-tauri/src/critique_commands.rs` reads a published edition from SQLite,
  projects the requested beat and its visual into a read-only
  `BlueprintReferenceProjection`, and returns deterministic overlay and clean
  reconstruction output without mutating the edition.
- `@excalidraw/excalidraw` 0.18.1 is installed as the only new npm dependency.
  Local fonts are copied to `public/excalidraw-assets/fonts/` and
  `window.EXCALIDRAW_ASSET_PATH` is set to `/excalidraw-assets/` before mount.
- Typed IPC clients live in `src/direct/{thumbnails,kept,voice,critique}.ts`.
  Frozen `editions.ts` and `jobs.ts` are untouched.

## Deferrals and limits

- Kept conflict resolution is not exposed through IPC yet; `kept_commit_card`
  rejects unresolved `ContradictsExisting` entries rather than silently
  promoting or replacing an item.
- Voice commands only drive the deterministic state machine. Microphone
  capture, playback transport and live Sarvam speech remain deferred.
- Critique compares structured sketch models only; photo/speech extraction and
  UI stage rendering remain deferred.
- Excalidraw local font assets are copied from the installed package (234 files,
  about 14 MiB). A future packaging pass may prune unused Xiaolai glyph subsets.
- No Cargo dependency, Cargo lockfile, SQLite migration or live Sarvam call was
  added.
