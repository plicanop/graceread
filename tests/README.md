# GraceRead desktop checks

Run the checks individually from the repository root on Linux. Stop other GraceRead dev servers first. The UI tests launch Tauri and need a working graphical session. Supply the text-only EPUB of Project Gutenberg book 11, *Alice’s Adventures in Wonderland*. The tests use temporary library profiles.

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
node tests/reader-desktop.mjs /path/to/pg11.epub
```

The reader test exercises chapter and page navigation, restoration, fullscreen, appearance, annotations, search and export. The optional `--saved-key` flag uses `secret-tool` and a temporary app identifier to test rejection of an invalid credential.

## Live checks

Connect through GraceRead first. These checks use the connection saved in the OS credential store and **consume Sarvam credits**. Only use the public test book. The companion and scan tests send passages or a rendered image of a passage to Sarvam.

```sh
node tests/reader-desktop.mjs /path/to/pg11.epub --companion
node tests/reader-desktop.mjs /path/to/pg11.epub --scan
node tests/voice-desktop.mjs
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib live_insights -- --ignored
```

- The companion test covers both translation models, summary, explanation, recall, local card retrieval, focus, playback, shelf filtering and Brain view. It plays audio through the configured output.
- The scan test checks recognition, note creation and retrieval after reopening the book.
- The voice test needs PipeWire or PulseAudio, the ALSA Pulse plugin and `espeak-ng`. It sends generated speech through a virtual audio device and checks transcription, replies, playback and interruption.
- The insights test checks Prism classification and cross-book matching with fixed sample text. It uses no personal notes.

For a hardware check, dictate from the Recall tab with a physical microphone, edit the transcript and save a card. Reopen the book and verify the card links to the passage. Test a handwritten photo separately and check the transcription before saving it.
