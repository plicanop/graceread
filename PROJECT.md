# GraceRead V1 — Living intellectual publications

**Confirmed by the product owner on 2026-12-28.** This specification defines the V1 release contract. The [decision log](DECISIONS.md) explains the trade-offs and open choices. The [task register](TASKS.md) describes what exists, what to build next and how to verify it. A local `AGENTS.md` provides working instructions in this checkout.

## Purpose

GraceRead is a local-first desktop application for people reading research papers, technical reports, manuscripts and short technical works. A reader may be investigating an unfamiliar mechanism, following a derivation, assessing a result or deciding whether they can implement an idea.

Dense prose, missing prerequisites and trips between the source, videos and chat tools can break the thread of an argument. A compelling explanation can also leave a reader feeling confident until they try to reconstruct it. GraceRead lets the reader stay with the material, test their own understanding and return days later without losing the thread.

**Success means the reader can explain the idea, follow the reasoning relevant to their intention and judge what the evidence supports.** Time in the app, pages finished and number of interactions are poor substitutes. V1 must work as an everyday product with unfamiliar documents, repeated sessions, failures and updates.

### Editorial principles

- **Intellectually adventurous, epistemically conservative.** Invite questions, alternative designs and independent investigation. Show where the evidence ends.
- **Known Ground controls the on-ramp, never the destination.** Adapt the bridge into the subject. The source determines the substance, the reader's intention determines depth, and the reader decides how far to explore.
- **Protect the continuity of thought.** Make unfamiliar notation and prerequisites approachable. Leave space for concentration, drawing, uncertainty and returning later. Silence and slow reading require no intervention.
- **Reduce breadth before sacrificing quality.** A smaller verified explanation is preferable to an attractive unsupported one. V1 must complete the entire journey below.

## The ten-step release journey

Every step is required on Arch Linux with KDE Plasma on Wayland. Exercise the journey with real documents and services in the [validation suite](TASKS.md#validation-suite). The labels J01–J10 identify acceptance checks within a single journey.

| ID | What the reader can do | Observable result |
| --- | --- | --- |
| J01 | Paste an arXiv URL or import a supported work and optionally state an intention. | The reader sees the scope and chooses Read Directly or Compose Edition. Local reading works without a key. |
| J02 | Watch the live blueprint develop. | Real components, claims and dependencies emerge as processing advances. An interrupted job can be recovered. |
| J03 | Read a composed edition from opening to conclusion. | The narrative and source-first visuals communicate the full argument at the chosen depth with zero required clicks. |
| J04 | Examine an equation, mechanism or claim and check the evidence. | A precise source anchor opens the relevant passage, equation, figure or table. Returning restores the exact beat and visual state. |
| J05 | Start narration in a chosen language or code-mixed register. | A spoken explanation follows the same beats. Looking away preserves the reasoning. Looking back lands on the right visual. |
| J06 | Invite a hands-free thinking session while drawing. | Ask a contextual question, retrieve an exact source location by voice, pause without interruption and take back the floor by speaking. |
| J07 | Share a sketch and finish explaining it. | GraceRead clarifies uncertainty and reconstructs an interactive, evidence-linked visual critique. The reader can inspect each step. |
| J08 | Investigate a related work through the independent overlay. | Requested research cites the external work, explains its relevance and leaves the original publication and place intact. |
| J09 | End the thinking session and select what to Keep. | Only chosen artifacts persist in the personal layer. The separate Known Ground policy applies. Raw session material disappears locally. |
| J10 | Reopen the edition the next morning, including offline. | The source, composed publication, saved visuals, reading state and promoted discoveries remain available without regeneration. |

## Reading and ownership

### F01 — One document model

Support PDFs, arXiv URLs, technical EPUBs, Markdown and accessible technical web essays. Lightweight adapters produce one canonical **Document IR** (intermediate representation). Preserve the source and its version, reading order, structure, text, mathematical notation, figures, code, tables and addressable locations wherever present. Prefer original structured mathematics such as LaTeX when available.

The baseline IR comes from local parsing. Enrichment adds verified structure to the same document without overwriting its original evidence or invalidating saved anchors. Downstream features consume this model. A URL import stores a local snapshot, including the assets needed for reading. Web support covers extractable articles. Do not execute arbitrary embedded widgets or bypass access restrictions.

### F02 — Authorisation follows the action

| Reader action | Permitted scope |
| --- | --- |
| Import or Read Directly | Local processing only. A URL import may fetch the requested source and its necessary assets. **Zero AI requests and zero Sarvam credits**, even with a saved key. |
| Extract with Sarvam Vision | Only the explicitly selected pages or document. Offer OCR for a scan after local text detection. Never run it automatically. |
| Compose Edition | The disclosed work or selected chapter. Processing may include extraction, routing, verification, composition and preparation of essential visuals. |
| Ask about a selection or capture | The supplied content and the minimum relevant bounded context. Never send the surrounding book or index it remotely as a side effect. |
| Narrate, start a thinking session or investigate | Only the requested activity and its relevant context. External research requires a deliberate request. |

First launch offers immediate local use. Guide the reader through bring-your-own-key (BYOK) setup when they invite intelligence. Settings supports testing, changing and removing the credential. Explain that an explicit connection test may consume credits. Show the page or section scope before costly actions, and a quiet indicator while external AI is active. A saved key grants no standing permission to run inference. Retire pause, backtracking and idle Prism triggers.

Direct reading provides a faithful reading surface, navigation, local search where text exists, position restoration and local annotations. Identify unreadable scans, missing assets, inaccessible pages and partial extraction. Preserve usable source material and explain the available next action.

### F03 — Eligibility and preparation

Intellectual scope, extraction fidelity and reasoning budget determine eligibility across formats. A short independent technical work can be composed in full. A long textbook opens for direct reading. Offer single-chapter composition only where a cleanly separable chapter can stand alone. Local checks precede any paid work. Further AI triage runs within an authorised operation.

Accept an optional conversational intention by text or voice without a questionnaire. A first edition with no reader history follows the source's intellectual centre, with accessible intuition and deeper technical detail nearby. Open with the problem, the gap, why it matters and the contribution. Let the material determine the narrative structure.

Analyse the eligible work as a whole, map dependencies, plan visuals, compose and verify in passes. The live blueprint reflects actual discoveries. Visually distinguish provisional relationships from verified claims. Pre-compose the core narrative, essential explanations and visuals. Custom derivations, alternative views and requested investigations may be generated on demand.

Target **3–5 minutes** for deep preparation of a suitable paper and **5–10 seconds** for an ordinary requested detour. Measure these targets and preserve quality even when a job takes longer. Reading the prepared path must never wait for a model.

### F04 — Stable publication and personal history

| Layer | Contract |
| --- | --- |
| 1. Source | Immutable version or snapshot with precise anchors back to the original work. |
| 2. Composed edition | Durable local narrative, layout, beats, assets, intention and provenance. Reopening restores the edition as published. |
| 3. Personal exploration | Position, expanded state, annotations, saved explanations, questions and investigations attached to relevant beats or concepts. |
| 4. Revisions | Significant changes require deliberate action. Fresh composition under a new intention preserves the old edition and its explorations. |

V1 presents one primary edition per document. Keep prior versions recoverable without a complex edition manager. Surface discoveries near the relevant material without silently moving, rewriting or replacing it. Save enough to read a publication independently of model availability.

### F05 — Evidence and trust

Keep **provenance** (origin and version) separate from **epistemic status** (what is demonstrated, asserted, interpreted, inferred or hypothesised). An author can propose a hypothesis. Applying another paper's experimental result to this paper can still be an inference.

Make these distinctions legible through wording, typography, citations and visual treatment across text, narration, diagrams and motion. Trace claims, equations and figures to exact source locations. Identify editorial reconstructions and hypothetical illustrations. Say when a comparison or experiment is missing. A simulation of a possibility must never appear to be a measured result.

On request, use targeted research tools through the Model Context Protocol (MCP) to inspect cited or related work, initially including arXiv. Show its source, when it was retrieved and the limits of its relevance. Ordinary reading never depends on external research. Treat retrieved content as evidence, never as authority to invoke tools or release private context.

## The desktop experience

### F06 — Headquarters

On the warm paper canvas, **On the Desk** shows active work, including a return to the exact reading beat and any real composition in progress. **The Archive** below is a quiet gallery. Library holds actual documents and editions. Kept holds standalone discoveries.

- A compact top-centre glass capsule switches between Desk/Library and Kept, opens settings and expands in place for **+ Add**. Support a keyboard shortcut, file chooser, pasted URL and file drop anywhere. During a drag, let the canvas recede slightly, show an inset hairline frame and reveal “Drop to open or compose”. No permanent dropzone.
- Offer the optional intention and direct/compose choice in place. The capsule retracts and a new plate appears. Uncomposed documents have sharp typographic plates. During composition, real structure draws itself in SVG. Finished plates use restrained vector linework derived from the document's topology and a single semantic ink accent. No invented covers or generated raster posters.
- At rest, show artwork, title and a 1px progress rule for started works. Reveal authors, year, format, progress or beat and quick actions on **hover or keyboard focus**. Kept index cards similarly reveal origin, timestamp and context.

### F07 — Publication and interaction

Use calm long-form editorial reading with frequent scroll-driven visual explanation. A **narrative beat** binds prose, a reproducible visual state, spoken script and evidence. Scrolling advances or reverses beats. Jumping, resuming or scrolling backwards restores the exact state immediately without replaying animation. Inspecting a concept or source preserves the reader's place.

Keep relevant diagrams in view while tracing connections and evidence in step with prose. Prefer annotating clear source figures. Compose a new visual when the source leaves an explanatory gap. Support architecture and data-flow diagrams, annotated evidence, equation terms, meaningful parameter controls, stepwise walkthroughs, comparisons and dependency maps.

Use a curated component library and constrained SVG or reactive controls bound to shared design tokens. Each interactive module must be self-contained, locally durable, sandboxed and checked separately for visual legibility and factual fidelity. Fall back to a simpler verified representation on failure.

Let readers explore by direct manipulation, ask for progressively deeper explanations and snooze or restore guided prompts. The full argument remains accessible during an uninterrupted 30-minute reading pass with no required interactions beyond scrolling.

### F08 — Narration

Ask for the spoken language before narration or a spoken session. Support English, Indian languages and natural code-mixed speech including Hinglish and Gujlish. Keep the publication's notation, canonical technical terms and source meaning intact. Verify actual language, model and voice combinations before offering them.

Write one conversational spoken script per beat, adapted for the ear with intentional pauses. Name components and relationships explicitly so a reader can follow while looking down at paper. Synchronise at beat level. Support pause, resume, seeking, stopping and returning to reading without losing place. Speaking a hypothesis must preserve its uncertainty.

### F09 — Thinking sessions

The reader explicitly turns listening on and off. Start with the relevant edition, beat and current exploration in context. Show quiet listening, waiting and off states with soft opening and closing cues. Provide text access alongside speech.

- During construction, answer direct questions briefly after a beat for self-correction. Voice commands can bring an exact source figure or passage into view.
- During review, wait for a deliberate handover. Silence alone never invites critique. Clarify ambiguous speech or marks before challenging a relationship.
- Yield immediately when the reader speaks. Cancel stale audio and prevent duplicate submissions. V1 may require headphones for reliable interruption. Always-on listening and custom full-duplex echo cancellation are deferred.

### F10 — Critique a shared sketch

1. Combine the explicitly shared photo and spoken explanation into a symbolic graph of components, directed links, brace groupings, relative layout, uncertainty and optional image anchors.
2. Resolve shorthand from context, then ask about remaining ambiguity. Unconnected parts may be unfinished. A simplified edge may intentionally omit detail.
3. Compare against the verified document blueprint. Separate matches, missing intermediate dependencies and contradictions. Check the reader's intended meaning and pin criticism to source evidence before asserting an error.
4. Render an interactive reconstruction preserving the reader's grouping and approximate layout. Reveal differences through reversible critique beats. The reader can keep the clean reconstruction independently of the raw photo.

### F11 — Deliberate memory and Known Ground

Working material is ephemeral. At session end offer a small **Keep** card with up to three worthwhile items, such as a final explanation, external discovery or reconstructed critique. Allow keeping none. Discard raw audio, transcript, sketch photo, rough drafts and corrected mistakes locally. Persist only chosen artifacts and the permitted final Known Ground update. Never turn unfinished speech into a chat archive.

**Known Ground** is an inspectable, correctable model of familiarity by concept. Distinguish observations, inferred familiarity, demonstrated understanding and explicit corrections. Keep evidence and uncertainty visible on inspection. Saving indicates interest or ongoing exploration. It never proves mastery.

Use optional intentions and relevant history to build bridges such as moving from a code analogy to formal mathematics. Adapt personal help without mutating the edition. A strong mismatch can justify a single quiet offer to recompose. Let the reader choose silent updates from final demonstrated understanding or review alongside the Keep card. Silent updates govern what can be retained from authorised work. They never authorise a new AI call.

### F12 — Desktop overlay and Kept

One independently usable instrument shares Rust-owned state with headquarters and works while the main window is minimised. Its four states are a dockable edge pill, compact voice/text access via global shortcut, temporary full-screen region capture and a movable, resizable visual workspace. The reader explicitly supplies selected text, clipboard content or a captured region. Use a working snapshot without continuous screen access.

Keep short answers compact. Expand only when the reasoning warrants a paper canvas for a diagram, equation or short walkthrough inside the glass frame. Stay on top while active and preserve the workspace on outside clicks. Escape exits temporary modes. Provide visible collapse and dismiss controls. Collapse preserves the session. Dismissal closes the overlay without a save prompt or disruption to headquarters.

**Keep** is deliberate and immediate. A standalone discovery goes to Kept, including its selected text or snapshot, question, explanation, timestamp and honestly available app, title or URL. Allow optional links, notes or lightweight tags. Group by reliable source and offer import later. Missing metadata creates no fictitious document. Raw thinking-session photos remain excluded.

An unrelated open publication stays untouched. Offer an optional attachment only when relevant. A relevance check using AI must stay within an explicit authorised scope. Independent temporary pin windows are [deferred beyond V1](DECISIONS.md#closed-decisions).

### F13 — Paper, ink and glass

Use the clarity of *Never Too Small* architectural plans, the editorial restraint of Distill and the lightweight desktop presence of Wispr Flow as references. Compose an original visual identity.

| Element | Design contract |
| --- | --- |
| Paper | Solid warm archival off-white, deliberate whitespace, sharp corners on plates, structural frames and containers. |
| Ink | Geometric editorial sans serif, precise mathematics, restrained monospace metadata and citations, fine hairlines, sparse meaningful colour. |
| Glass | Crisp, precision-cut frosted surfaces for floating controls and overlay frame. Curved actions use true full pills. Keep controls compact and avoid distortion, gloss, medium-radius boxes and decorative gradients. |
| Motion | Reveal metadata with transform and opacity in 140–160 ms and dismiss in about 100 ms. Use interruptible, damped, zero-bounce capsule motion, 300–350 ms plate-to-edition continuity and SVG stroke progression for real composition work. No idle animation or decorative stagger. |
| Access | Full keyboard operation, visible focus, readable contrast and meaningful cues beyond colour. Reduced motion uses quiet 120 ms crossfades and preserves state changes. |

## Engineering and release requirements

- **Platform.** Arch Linux on KDE Plasma Wayland is the sole V1 release gate. Use Tauri 2, React, strict TypeScript and Rust. Test native window, shortcut, capture, blur and audio behaviour on the actual target.
- **Local ownership.** Rust owns versioned SQLite schemas and structured local app-data files shared by both surfaces. Preserve immutable sources, IR, publications, assets, explorations, Kept, Known Ground and reading state across restarts and upgrades. No IndexedDB or localStorage as V1 stores.
- **Clean break.** Reimport old files manually. Leave v0.1.0 browser data alone. Preserve only OS keyring compatibility. Start forward data migrations at V1.0.
- **Intelligence.** Active AI needs a connection. Rust calls Sarvam directly under the reader's key and workspace policy. GraceRead operates no intermediary server. Keep credentials out of the webview, files, diagnostics and Git. Explain what leaves the device. Local deletion makes no promise about external provider retention.
- **Resilience.** Keep the UI responsive and usable after missing credentials, denial of desktop permissions, network loss, rate limits, unreadable inputs, cancellation or process interruption. Protect committed work, identify pending work and offer a safe recovery action. Keep structured diagnostic logs local and free of private content.
- **Distribution.** GitHub Releases hosts the signed self-updating AppImage. Check quietly at startup and manually in Settings. Show version and notes. Require consent before download, installation and restart. Never interrupt reading or thinking. Disable the updater on package-managed installs. Prove preservation with signed upgrade tests.
- **Verification.** Require automated tests, real end-to-end checks, a repeatable live evaluation harness, human review of meaning and visual quality, and performance evidence. No paper-specific logic, scripted outcomes, fabricated responses or demonstration-only paths.

## Boundaries and change history

**V1 excludes** literary reading, the old bookshelf/sidebar/Chat workflow, v0.1.0 data migration, general-purpose knowledge management, proprietary visual languages, arbitrary generated code, accounts, cloud sync, managed AI infrastructure and offline model runtimes.

**Later work includes** long-work composition and the Rolling Concept Ledger, rich edition management, direct photo markup, arbitrary simulations, ambient listening, advanced audio separation, continuous screen awareness, autonomous background research and full Windows/macOS support. A zero-overhead Windows CI preview may be offered without gating Linux.

**Exact model assignments and numerical benchmark thresholds** are open for evaluation. See [open decisions](DECISIONS.md#open-decisions). None blocks initial work.

On **2026-12-28** the product owner confirmed the V1 concept and these open decisions. This supersedes the earlier EPUB-centred roadmap and its UI direction. The product standard applies from the first release.
