# GraceRead verification

See the [T02 evaluation harness](evaluation/README.md) for the pinned paper corpus, offline checks and separate live probe.

## T01 local PDF reader

Run from the repository root on Arch Linux, KDE Plasma Wayland, x86-64. Install the [application prerequisites](../README.md) and Poppler utilities including `pdfunite`. The desktop test also needs Python 3, ImageMagick, `secret-tool` with an unlocked Secret Service, `strace`, `ip`, `unshare` with unprivileged user namespaces enabled, and the 12-page IJS specification at `/usr/share/doc/ijs/ijs_spec.pdf`. The tested copy has SHA-256 `a1a0cb8987b5367fa431e4f0dc56ee9c1f510fc5d69d8a64f55f3b56d91060f4`.

```sh
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --locked
python3 tests/direct-desktop.py
```

The [runner](direct-desktop.py) serves the built assets and [test driver](direct-flow.js) on an ephemeral loopback port and starts `npm run tauri dev` with an isolated app identifier. Every case uses a temporary XDG data, configuration and cache directory. The runner creates and removes a random, non-working keyring entry under that identifier for half the runs. It checks key presence through the native lookup. No real key or provider call is required.

| Environment | Empty test keyring | Populated test keyring |
| --- | --- | --- |
| Normal host networking | Fresh import and process restart | Fresh import and process restart |
| Network namespace with only loopback and no route | Fresh import and process restart | Fresh import and process restart |

Each case opens real PDF bytes through the file input and exercises drop, navigation, phrase search, passage selection, annotations, duplicate and corrupt imports, and an image-only copy of page one. It enables the historical hint preference before React starts, backtracks twice and waits 93 seconds. The second launch reopens the saved page and scroll offset, follows the saved passage and edits the note. The runner checks source bytes, SQLite integrity, unchanged browser storage and zero automatic OCR. It traces IP connections and datagrams across the app and its subprocesses. Only the test server is allowed. The check fails if tracing observes no traffic at all.

Use `python3 tests/direct-desktop.py --quick` during iteration. It shortens the wait and cannot verify the old idle threshold. The desktop driver synthesises UI events in the native webview. It does not automate the operating system’s file chooser or send a chargeable OCR request.

Additional native checks can run without a provider request.

```sh
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib system_keyring_round_trip -- --ignored
DBUS_SESSION_BUS_ADDRESS=unix:path=/dev/null cargo test --manifest-path src-tauri/Cargo.toml --locked --lib unavailable_keyring_fails_closed -- --ignored
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib native_prompt_masks_input_and_handles_cancel -- --ignored
```

## Legacy checks

The EPUB, companion and voice desktop scripts in this directory target the previous application shell. Their original instructions are available in Git at `fd84cb3:tests/README.md`. They do not qualify V1. Keep live tests separate and explicitly authorised because some use saved credentials and consume credits.

## T05 multi-format desktop checks

Use the T01 prerequisites above and the pinned offline Olah snapshot in `tests/evaluation/cache/olah.html`. Run `npm run build`, then `python3 tests/direct-desktop.py --headquarters` and `python3 tests/direct-desktop.py` in order. Keep the built assets and debug binary fixed during each run. The server loads assets at startup and each restart uses the same binary and port.

The first command after the build exercises both input paths and all six file extensions. The full matrix also runs the PDF regression, a technical EPUB, Markdown, static HTML, Olah and a hostile sparse snapshot. It checks indexed browser selections, search and saved highlights, editor safety, position and quote restoration, editing and deletion. The test server instruments only its in-memory copy of the client to detect forbidden rendering or extraction requests. Normal commands reach the real Tauri handlers. The harness checks computed motion and transparency using session settings, focus return and the shared metadata CSS rule. Simulated input does not establish native chooser, physical drag or screen reader support.
