# T03 · KDE Plasma Wayland validation

2026-12-28 · Arch Linux x86_64 · base `497a79f` · [F12–F13](../PROJECT.md#f12--desktop-overlay-and-kept) · [D-015](../DECISIONS.md#d-015--validate-one-native-desktop-first) · [O-01](../DECISIONS.md#open-decisions)

The [isolated Linux example](../src-tauri/examples/t03/main.rs) exercises GTK3 and the same Wry/WebKitGTK stack as the app. It uses ephemeral webviews, bundled local content, the shared [tokens](../src/styles/tokens.css) and no reader data. No server, keyring access, live Sarvam calls or credits. The runtime app configuration and T01 UI are unchanged. This is a development binary. Packaged AppImage qualification remains with T13.

## Verdict

**Partial validation.** Proceed with a solid Glass fallback and native Rust audio for the next integration checks. Defer independent pins pending product review. T03 is still open for the behaviours below.

| Area | Status | Evidence or remaining check |
| --- | --- | --- |
| Intel rendering and solid overlay | Pass in comparison | Both 680×68 surfaces visible at top centre, above other windows. Original invisible render unresolved. |
| Shared Rust state | Pass in probe | Desk and Overlay acknowledged the same update after Desk minimised. |
| Input and focus | Partial | NONE and input region sent. Live click-through, ON_DEMAND, Escape, focus return and resize unverified. |
| Compositor frost | Blocked | KWin blur disabled. Solid surface legible. Successful apply and clear unverified. |
| Global shortcuts | Pass with caveat | Bind, activation, release and changed triggers verified. Two mappings persisted in KDE. |
| Screenshot | Partial | Two successful captures at 1×. Cancellation, window-only selection and fractional DPI unverified. |
| WebKit microphone | Pass for permission wiring | Default denied, wired stream opened. Optional media plugins absent. |
| Native microphone and playback | Partial | First replay unheard, second speaker replay clear. Headphones unverified. |
| O-01 | Recommend deferral | Independent pin movement and privacy lifecycle remain unproven. |

## Host evidence

| Check | Observed |
| --- | --- |
| Kernel | `uname -r` 7.3.10-zen1-1-zen, linux-zen 7.3.10.zen1-1 |
| Session | KDE, Wayland, wayland-1. plasma-workspace 6.8.4-1, kwin 6.8.4-3, kscreen 6.8.4-1 |
| Portals | xdg-desktop-portal 1.22.2-1, xdg-desktop-portal-kde 6.8.4-1. Live session bus exposes GlobalShortcuts v2 and Screenshot v2, AvailableTargets 0 |
| Sound | pipewire, libpipewire and pipewire-alsa 1:1.6.12-1, wireplumber 0.5.21-1, alsa-lib 1.2.16.1-1 |
| WebKit and GTK | webkit2gtk-4.1 2.54.5-1, gtk3 1:3.24.52-2, gtk-layer-shell 0.10.1-1, glib2 2.90.3-1 |
| Wayland | wayland 1.26.0-1, wayland-protocols 1.50-1. Client headers and shared library present. pkg-config returned 3.24.52, 2.54.5, 1.26.0, 0.10.1 for gtk+-3.0, webkit2gtk-4.1, wayland-client, gtk-layer-shell-0 |
| Compositor | `wayland-info` advertised zwlr_layer_shell_v1 v5, ext_background_effect_manager_v1 v1, zwp_linux_dmabuf_v1 v6 |
| Graphics | Intel Alder Lake-P GT1 UHD 8086:46a3, i915, Mesa 1:26.3.3-1. NVIDIA GA107 RTX 2050 10de:25ad, nvidia open kernel module 620.85.02, nvidia-utils 620.85.02-1 |
| Layout | `kscreen-doctor -o` showed eDP-1 priority 1 at (0,0), 1920×1080 @144.15 Hz. HDMI-A-1 priority 2 at (1920,0), 1680×1050 @59.95 Hz. Both scale 1, unrotated, extended desktop 3600×1080 with a 30px gap below HDMI |
| Toolchain | Rust/Cargo 1.101.0, Tauri 2.13.1, Wry 0.58.2, Rust gtk 0.19.0 and webkit2gtk 3.1.0. Host `ss -tlnp \| grep 1420` returned no listener |

## Portal identity and T13

**Failed twice, then recovered after local validation and explicit authorisation.** With no installed desktop entry, then with a symlink to a syntactically valid entry containing an unresolvable `Exec=t03 shortcuts`, Registry.Register returned the same error before any dialog.

```text
Error: Error { domain: g-io-error-quark, code: 36, message: "GDBus.Error:org.freedesktop.portal.Error.Failed: Could not register app ID: App info not found for 'com.graceread.T03'" }
```

GIO direct file lookup returned `TypeError: constructor returned NULL`. An absolute executable path fixed local lookup. Verified a readable absolute symlink in `~/.local/share/applications`, successful `desktop-file-validate`, Type=Application, Hidden=false, executable permission and GDesktopAppInfo lookup by filename. The shell, user manager and running portal all had XDG_DATA_HOME unset (default ~/.local/share) and identical XDG_DATA_DIRS, with user and system Flatpak exports followed by /usr/local/share and /usr/share. The portal service was active/running. Filtered journal showed only service startup. No cache rebuild was required for discovery. One fresh registration succeeded.

**T13 requirement.** Install an XDG-discoverable `com.graceread.app.desktop` matching the production portal ID. Ensure Exec resolves to a stable executable even after AppImage replacement, quoting paths containing spaces. Verify by GIO lookup and a live portal session on a clean host. The AppImage's internal desktop file alone does not establish host discovery. Register the peer before its first portal call if using the [host registry](https://flatpak.github.io/xdg-desktop-portal/docs/api-reference.html). Handle missing desktop integration gracefully, including direct launch without installation.

## Wayland portals

**Pass · GlobalShortcuts.** A single registered D-Bus peer created a session, bound `graceread-t03` once, and listed the result. Each returned response 0. KDE and the operator confirmed Ctrl+Alt+Shift+G. The probe received Activated and Deactivated with t=0 on both. Use the event kind and session/action IDs, never deduplicate solely by timestamp. This mode logs events without showing the overlay.

**Pass with caveat · user changes.** ConfigureShortcuts returned without a D-Bus error. The operator reported no T03 entry under that label. During the session ShortcutsChanged delivered `Ctrl+Alt+Shift+H, Ctrl+Alt+Shift+G`. A fresh ListShortcuts confirmed both and kglobalshortcutsrc independently showed both triggers. This demonstrates a live additional binding, not replacement of G. The [portal API](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html) permits only one bind per session, has no programmatic unbind and supports user configuration in v2. Refresh displayed triggers on changes. Close the [session](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Session.html) at exit. Do not edit the user's KDE configuration. Offer a visible local invocation on denial. No global-shortcut plugin was used.

The operator confirmed pressing H and more activation/release pairs arrived. The signal identifies the action, not the physical key. After Session.Close and removal of the verified symlink, GIO no longer found the entry. No cache refresh was needed. **Retained KDE mapping** in `~/.config/kglobalshortcutsrc` (absent before testing, left for the owner to manage).

```text
[com.graceread.T03]
graceread-t03=Ctrl+Alt+Shift+G\tCtrl+Alt+Shift+H,Ctrl+Alt+Shift+G,GraceRead T03 overlay test
```

**Pass for desktop capture, caveat for scope.** Screenshot v2 with `interactive=true` on the same connection returned code 0 twice. The first user-approved PNG was 3600×1080, exactly the combined extents. After HDMI was disconnected, kscreen-doctor showed eDP-1 alone at 1920×1080 scale 1 and the second PNG was 1920×1080. Both went to Pictures. Only the first 24 bytes of the PNG were read, without decoding pixels, copying, uploading or retaining a fixture.

**T11 consequence.** A successful interactive Screenshot response can include both monitors and persist a file. Do not infer a region grant from that result. Prefer a user-selected window via ScreenCast with a single frame and immediate stream/session closure if a file-free path is needed. Otherwise require explicit preview and crop before sending anything. Derive the transform from each output's logical rectangle, transform and actual frame size, split selections at monitor boundaries, floor starts, ceil ends and clip to bounds. Never assume a single GTK integer scale. Tested only at 1×. Fractional/mixed DPI, negative origins, rotation, window-only selection, exact crop alignment and ScreenCast remain unverified. Both files were individually removed with permission after matching timestamps, lengths and dimensions. The operator confirmed Capture on the first and reported no cancellation on the second. **Denial unverified** after two success responses. No further screenshot requests.

## Layer surfaces and rendering

**Pass for Desk DMABUF, limited to Intel.** No `WEBKIT_DISABLE_DMABUF_RENDERER` override was set. The visible Wry Desk handled input. Mesa sent `zwp_linux_buffer_params_v1.create_immed` for 440×240 buffers. The parent held six DMA-BUF descriptors exported by i915. The parent and all three WebKit web processes opened renderD128 (0000:00:02.0, i915). These observations support leaving the default enabled on this path. They say nothing about NVIDIA offload. The accessibility bus was unavailable (`Failed to connect to socket /run/user/1000/at-spi/bus_1: Connection refused`). Assistive technology remains unverified.

**Initial failure · mapping.** The example resolved GTK3 layer-shell at runtime (reported protocol 4 against KWin's advertised 5). Both layer windows passed the hidden, unrealised assertion. The operator saw Desk minimise but no capsule after two clicks. Wayland reported `set_keyboard_interactivity(0)`, `set_anchor(1)`, `set_margin(18, 0, 0, 0)`, `set_size(680, 68)`, `configure(503394, 680, 68)` and `ack_configure(503394)`. A configure acknowledgement proves negotiation only. No positive visual result can be inferred from it.

**Blocked · compositor blur.** KWin's `Plugins/blurEnabled` was false, with no blur among 31 loaded effects. The manager global exists independently of the blur capability. Both clicks produced the following diagnostic. Stopped blur attempts, left the setting unchanged.

```text
blur=true 680x68 Err(UnsupportedPlatform("\"apply_wayland_blur()\" needs a compositor with blur through ext-background-effect-v1."))
```

The disabled path exercises the unsupported return. A successful apply, frosted appearance and successful clear after a real effect still require a separate human-approved run with blur enabled.

**One solid comparison.** Confirmed `webkit2gtk-4.1 2.54.5-1`. The [comparison mode](../src-tauri/examples/t03/desktop.rs) requests 680×68 via `set_size_request` on both hidden windows. Both pre-map checks and GTK map events reported 680×68. Both initialised layer-shell before realisation and first map. No blur calls or desktop setting changes. Top anchor, overlay layer 3, keyboard NONE on both. Filtered WAYLAND_DEBUG evidence follows.

| Surface | Logical geometry and configure | Paint evidence |
| --- | --- | --- |
| Wry | wl_surface#58, margin 18, configure/ack 505178 | GTK draw, buffer #65 with input region #66, then Mesa DMA-BUF #70 at 680×68, attach and commit |
| GTK label | wl_surface#59, margin 110, configure/ack 505180 | GTK draw, buffer #69 attached, default input region, commit |

Both `WEBKIT_DISABLE_DMABUF_RENDERER` and `WEBKIT_DMABUF_RENDERER_FORCE_SHM` were unset. No Wayland protocol error or Error 71 was observed. No forced-SHM run. The full KWin loaded-effects query via busctl listed 31 effects including translucency, with no built-in or identifiable third-party blur. activeEffects returned `as 0`.

**Shared state.** Desk, Overlay and hidden Pin each acknowledged reading 0 and later 1 from one Rust-owned in-memory counter. The update occurred one second after `iconify()` and loss of Desk focus. GDK reported `desk-minimised=false` throughout, so do not use this state bit as proof of KWin minimisation. This exercises shared state and live webviews, not production SQLite persistence.

**Human pass for solid appearance, anchoring and stacking.** The operator saw both controls above other windows, legible with clear capsule corners after Desk minimised. This supports using default DMA-BUF on Intel. The exact cause of the first invisible render remains unresolved. The comparison changed explicit size requests, map timing, presence of the native control and blur handling together. Preserve explicit size requests. In a separately approved follow-up, vary one factor per run.

**Partial or unverified.** NONE reached the compositor. A rounded input region was submitted and the geometry test passes. An actual corner click, focus behaviour under NONE and ON_DEMAND, Escape return to a browser, visible dismissal, resize/reposition, and persistence across outside clicks were outside the single visual comparison. Revisit those before qualifying T11.

## Microphone and playback

**Pass for permission routing.** Both isolated Wry launches reported `default media-stream=true`, secure context and mediaDevices present. Each required an explicit click.

| Run | Observed result |
| --- | --- |
| Default, no permission callback | `Default media NotAllowedError 2133ms`. This denial took just over two seconds. The operator recalled a stream indicator. Only the wired process logged an opened stream. |
| Wired GTK permission-request | `permission-request allow=true`, then `Wired media Stream opened and stopped 135ms`. The exact local top-level URI was `t03://localhost/`, with navigation restricted, frames blocked, one audio-only grant, no camera and immediate track stop. |

The [probe](../src-tauri/examples/t03/desktop.rs) has only a trusted local test document. Never grant based on the top-level URI alone in a reader that can embed external frames. Wry 0.58.2 has an optional permission handler and Tauri 2.13.1 exposes `on_permission_request`. The app entry point sets neither. A callback still needs a trusted, frame-isolated view, a current invitation, one-shot scope and revocation on close. A returned stream alone does not establish usable samples.

**Caveat.** GStreamer and gst-plugins-base 1.28.10-2, gst-plugin-pipewire 1:1.6.12-1. The wired process emitted the following warnings. Both element lookups failed with gst-inspect-1.0 and gst-plugins-bad was absent at measurement time.

```text
GStreamer element audiornnoise not found. Please install it
GstWebRTC plugin not found. Make sure to install gst-plugins-bad >= 1.20 with the webrtc plugin enabled.
```

The missing [WebRTC plugin](https://gstreamer.freedesktop.org/documentation/webrtc/index.html) belongs to gst-plugins-bad. [audiornnoise](https://gstreamer.freedesktop.org/documentation/rsaudiofx/audiornnoise.html) belongs to the separate rsaudiofx plugin. The Arch repository lists gst-plugin-rsaudiofx 0.15.4-3 and that package was also absent. Installing gst-plugins-bad alone would not establish noise suppression. The synced repository requires GStreamer 1.28.10-3 for gst-plugins-bad while this host had 1.28.10-2. Installation was deliberately skipped to avoid a partial upgrade. Revisit these elements only after a normal full system upgrade (`pacman -Syu`) if T09 still considers browser WebRTC or noise suppression. No package changes or system upgrade were performed.

**Native audio · partial pass.** The [local test](../src-tauri/examples/t03/audio.rs) queued a 440 Hz cue and requested 30 blocks of 100 ms from the existing CPAL microphone implementation. It closed input, drained the resampler and queued the mono buffer through Rodio. Both runs returned `Local test Ok(Ok(()))`. Counts include the padded tail. No audio was written or transmitted.

| Run | Local measurements at 16 kHz mono | Human result |
| --- | --- | --- |
| First | 51,176 frames, peak 0.2598, 0 near full scale | **Fail.** No audible voice replay. No confirmed headset route. |
| Second | 51,176 frames, peak 1.0000, 12 near full scale | **Pass on built-in speaker.** Tone and clear voice replay. Potential clipping warrants a gain check. |

Read-only wpctl checks after the first run and before the second found the built-in HD Audio Speaker and Digital Microphone at volume 1.00. No active headphone sink appeared in the first route check. The first failure remains unexplained. Verify the selected input and output in T09, include a level check and a short local playback confirmation, and repeat with a physical headset. A successful device callback alone does not certify a working listening path.

**T09 and T13.** Native capture avoids WebKit permission routing and the optional browser media plugins missing on this host. Prefer it for T09. Test default-device capture and playback from the T13 AppImage on a clean reference system, including ALSA's PipeWire plugin discovery and denied or absent devices. If browser audio is retained, check GStreamer plugin discovery and ABI compatibility inside the bundle, including independent checks for WebRTC and noise suppression. Never silently fall back to a second microphone path after denial.

## O-01 · temporary pins

**Recommendation to product and desktop engineering — defer independent temporary pins beyond V1.** Keep the four [F12](../PROJECT.md#f12--desktop-overlay-and-kept) modes and deliberate Keep. A separate pin adds another surface, web process in this probe, input region, monitor/scale state and dismissal path. A pin can outlive the context that granted access or reveal content during capture. The probe implements movement between two edge offsets and a separate close action. Its hidden pin shared the counter. Independent visual movement, free dragging, focus transitions, multi-monitor transfer and simultaneous dismissal are unproven. Require explicit owner approval before closing O-01. Reconsider after measuring multi-pin cost and proving single-action cleanup and capture exclusion.

## Platform choices

- **T05.** Use the shared Glass tokens for controls with solid Paper beneath text. Webview backdrop filtering can sample the app's own content. Only ask KWin for blur on a separate transparent native surface. Honour the reduced-transparency preference by clearing the compositor effect and using `--gr-glass-fallback`. A protocol advertisement or a successful request alone cannot prove the visual result.
- **T09.** Prefer the existing [Rust microphone path](../src-tauri/src/sarvam/voice/microphone.rs). CPAL 0.16 here goes through ALSA. The installed default ALSA configuration selects PipeWire. This is distinct from implementing a native PipeWire client or asking a browser for microphone permission. Retain one explicitly invited capture owner, stop and drain on cancellation, and provide text fallback for denial, disconnects or overruns. Keep playback-only narration independent. A short local replay cannot verify echo cancellation, interruption, device switching or multilingual STT.
- **T11.** Keep a single overlay controller in Rust. Set `.visible(false)` and initialise GTK layer-shell before realisation or first map. Map with no exclusive zone. Use NONE for a passive pill and ON_DEMAND for text, never exclusive keyboard control. Have a visible dismiss action because an unfocused surface cannot receive Escape. Track focus and session cleanup separately. Recompute input and blur regions in surface-local logical units on size or output changes. A normal window or in-app action remains necessary on unsupported desktops.
- **T13.** Use runtime lookup of GTK3 `libgtk-layer-shell.so.0` via libloading (ISC). Check all symbols and layer protocol v4+ before calling init. Keep the handle alive for GTK callbacks. The example's ELF dependencies include libgtk-3 and libwebkit2gtk-4.1 with no direct gtk-layer-shell requirement. Exercise the AppImage both with and without the host library and with a matching GTK ABI. Validate GNOME/X11 fallback separately. [window-vibrancy 0.9.0](https://github.com/tauri-apps/window-vibrancy/pull/237) (MIT or Apache-2.0) adds Wayland support absent from Tauri's locked 0.8.1. These versions coexist only for the spike. The raw-window-handle adapter borrows GDK's live display and surface for the synchronous call. Avoid holding either across unmap.

## Reproduce

Use the installed Arch packages above and a real Plasma session. Run from this worktree's `src-tauri` with the locked Rust dependencies cached. All tests below are local. Start each interactive mode only with a human present.

```sh
cargo fmt --check
cargo clippy --offline --locked --all-targets --jobs 3 -- -D warnings
cargo test --offline --locked --jobs 3
cargo test --offline --locked --jobs 3 --example t03
cargo build --offline --locked --jobs 3 --example t03
readelf -d target/debug/examples/t03
```

- Use `target/debug/examples/t03 compare` for the solid comparison. It minimises Desk after two seconds, shows both surfaces, then increments the shared counter. End with Dismiss or Ctrl+C.
- Use `target/debug/examples/t03 overlay` with a safe, visually detailed background. Minimise Desk, increment the counter, compare Solid and Blur, resize, open and move Pin, enable keys, focus a control and press Escape. Check a click inside a transparent corner against an underlying target. Dismiss also ends the test process.
- For `shortcuts`, prepare a separate test desktop ID in a user-approved XDG applications location. Use the [template](../src-tauri/examples/t03/com.graceread.T03.desktop.in) with the absolute executable path substituted. Check that GIO can resolve it. Never overwrite an existing entry. Use the test session commands `list`, `configure`, `capture` and `quit`. Confirm the binding before pressing it. Change only the probe action. Cancel a capture, then select a non-sensitive window or area. Remove only the test link at the end and check KDE Shortcuts for retained bindings.
- Use `default` and `wired` in separate processes. Each needs an explicit button click and immediately stops any returned media tracks. Use `audio` with headphones at safe volume. Only the button starts a tone, short microphone capture and local replay.

**Verification.** Format, offline strict all-target Clippy, example build, 3 probe tests and 14 default application tests passed. Eight opt-in tests stayed ignored. Tests cover pill hit geometry, audio origin and type filtering, and PNG header dimensions. They do not certify compositor behaviour.
