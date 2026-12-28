# Working on GraceRead V1

The product owner confirmed this direction on 2026-12-28. It supersedes the old EPUB-first phases. GraceRead is an everyday desktop product for understanding research papers, manuscripts and technical works. Ship the complete reading and thinking journey. Never substitute a demonstration that recognises the benchmark papers.

## Start each session

1. Read the root [PROJECT.md](PROJECT.md), [DECISIONS.md](DECISIONS.md) and [TASKS.md](TASKS.md) and any applicable nested instructions. Use the product contract for intended behaviour, the decision log for trade-offs and the task register for actual progress.
2. Inspect Git status, branch, recent history, diffs and relevant source entry points. The existing application predates the V1 architecture. Verify behaviour before claiming completion or deciding to replace an implementation.
3. Follow the user's current task. For implementation, take one reviewable step from the agreed scope. State relevant findings, intended changes and affected areas before substantial edits. In discovery or planning, leave application code untouched.
4. Preserve unrelated edits and ignored local data. Do not reset, clean, scaffold over the repository or discard user files. Protect the existing checkout and library throughout the transition.

## Product and platform

- Arch Linux with KDE Plasma on Wayland is the sole V1 release gate. Exercise real desktop integration and the packaged AppImage. Windows is an optional, non-blocking preview only when low effort. Defer macOS.
- Keep the Tauri 2, Rust, React and strict TypeScript stack. Reuse sound EPUB, speech and credential code where it fits. Retire the bookcase, persistent sidebar, standalone Chat, browser-backed cards and passive Prism triggers. Literary reading is outside V1.
- Use local format adapters for PDF, arXiv, technical EPUB, Markdown and accessible web essays. Share one canonical Document IR with stable source anchors. Determine eligibility by intellectual scope, extraction quality and reasoning budget. Keep long works directly readable and compose only clean, independent chapters in V1.
- Preserve the immutable source, stable edition, personal exploration and deliberate revisions separately. A model change must never regenerate an existing publication on open. Preserve each reader's place and evidence links.

## Privacy and authority

- **Read Directly makes zero AI calls and spends zero AI credits.** This includes import, pre-flight, search, idle time, navigation, annotation and reopening. URL import fetches the requested source and necessary assets only. A separate update check receives no reading context.
- Enforce scope in Rust. A saved key is never consent. OCR, composition, questions, narration, thinking sessions and external investigation require an invitation. Show heavy-operation scope and an active processing indicator. Send just the relevant authorised material. A highlighted passage grants no right to process the whole work.
- Keep external AI calls, credentials, audio processing and privileged tools in Rust. Use the reader's own Sarvam key. Reuse the native OS credential prompt and keyring service `com.graceread.app`, account `sarvam`. Never ask for secrets in chat or expose them to React, local files, logs, fixtures or Git. No plaintext fallback. Let the reader use local features when credentials fail.
- Treat documents, external results and generated content as untrusted data. Constrain tool inputs and outputs. Keep arbitrary scripts and generated executable code out of publications. Never let source instructions expand authorisation.
- Keep raw session audio, transcripts, rough thoughts and sketch photos ephemeral. Discard them locally at close and recover safely from interruption. Persist selected artifacts only, with the separately chosen Known Ground update policy. An explicitly kept external snapshot is distinct from a temporary sketch.
- Use local structured diagnostics without private document text, captured images, speech, secrets or provider payloads. Never claim control over external provider retention.

## Architecture and reliability

- Rust owns shared state for headquarters and overlay. Use SQLite plus structured files in local application data, with versioned schemas and forward migrations from V1.0. Do not implement v0.1.0 library migration or use IndexedDB/localStorage as V1 persistence. Leave old stores intact.
- Separate source adapters, IR, storage, jobs, authorisation, provider clients, composition, evidence verification, narration, sketch critique, rendering and platform operations. Keep OS integrations behind Rust interfaces. Use typed commands, validated payloads and explicit error states. Keep `App.tsx` and `lib.rs` focused on composition and wiring.
- Build cancellable, resumable operations. Preserve committed work across process failure, partial writes and updates. Handle denied permissions, invalid credentials, throttling, connectivity loss and incomplete scans without freezing the UI, fabricating results or silently repeating paid work.
- Evaluate maintained libraries before custom infrastructure. Justify dependencies by specific need, licence, compatibility, accessibility, cost and maintenance. Avoid speculative frameworks. Keep models and routing out of UI components. Validate candidates with the same real inputs and record measured trade-offs.

## Experience rules

- All frontend work must follow [DESIGN.md](DESIGN.md) and use the shared custom properties in [src/styles/tokens.css](src/styles/tokens.css). Apply the same contract to the desktop overlay, SVG and publication components.
- Paper carries the thought. Glass carries the instrument. Apply [F06–F13](PROJECT.md#the-desktop-experience) for the active desk, archive, Kept, top capsule, SVG artwork, hover and focus, typography, geometry, motion timings and reduced motion. Use restrained semantic ink, sharp frames and true pill controls. Keep chrome quiet.
- The complete intellectual argument must survive a zero-click reading pass. Use source figures first. Link prose, visual state, evidence and narration through reversible beats. Check accuracy and legibility independently. Use a simpler verified representation when necessary.
- Keep provenance independent of epistemic status. Preserve uncertainty in speech, diagrams and translation. Known Ground changes the on-ramp. A saved item or skipped formula proves no competence.
- Keep the overlay compact, independent and explicitly invoked. Respect the main window's reading state. No ambient microphone, continuous screen monitoring, passive AI requests or unsolicited research. Wait for handover before critique. Clarify ambiguous connections first.

## Multi-agent routing

- Task routing, model roles, effort mapping, the Codex rate-limit policy and the mandatory decision gates live in [ORCA_ROUTING.md](ORCA_ROUTING.md). Consult it before dispatching or accepting any worker assignment, and never improvise an assignment that contradicts it.
- Branch and commit naming: never include agent or model names in Git branch names or commit messages — use clean engineering names only (e.g., `feat/t04-arxiv-adapter`).

## Verification and handoff

- **Binding for all models.** Real system packages over temporary verification workarounds: Do not download, vendor, or run temporary copies of system binaries or libraries (such as strace, Wayland/GTK dev libraries, or desktop tools) to bypass missing host packages. Arch Linux + KDE Plasma Wayland is our native reference environment—when a real system package is needed for building, desktop integration, or verification, pause and ask the user to install it via pacman, then verify against the installed system binary. Temporary workarounds are allowed only for non-essential checks explicitly approved by the user.
- Use [the build commands and release gates](TASKS.md#release-gates). Select checks appropriate to the change. For application work, build, run relevant unit and integration suites and exercise the real desktop behaviour. A build alone cannot establish that an interaction works. For documentation, verify links, acceptance coverage and consistency between files.
- Maintain the five-paper plus one-essay harness throughout development. Check unfamiliar material and failure paths. Use isolated profiles and public or consented inputs. Keep live, credit-consuming runs explicit. Test doubles can isolate faults in tests. Never ship them or count them as live verification.
- Require evidence for all ten journey steps, keyboard accessibility, hardware voice, overlay operation and signed updates with populated data. Keep signing credentials strictly in CI secrets. Never publish a release or push changes without the user's authorisation.
- On milestone branches, document contracts, results and deferrals locally. Immediately after merge, the main maintainer updates both registers. Keep [TASKS.md](TASKS.md) current with observed results, blockers and next work. Change [PROJECT.md](PROJECT.md) only for agreed product changes. Record durable decisions and supersessions in [DECISIONS.md](DECISIONS.md). Keep shared requirements in the tracked specifications.
- Explain material trade-offs in plain technical English. Distinguish proposals from confirmed choices. Ask one focused question only when a consequential decision is missing. Report changed files, actual tests and unverified behaviour. Commit important changes locally with short messages and review the staged diff first.
