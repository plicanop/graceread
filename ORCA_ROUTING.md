# GraceRead V1 — Orca Routing Contract

This file is the binding routing contract for all multi-model work on
GraceRead V1. The `coordinator` agent decomposes and dispatches strictly by
this table; workers accept only the assignments mapped to them here.
Discovered against the live environment on 2026-12-28.

## Discovered environment

| Item | Value |
| --- | --- |
| OpenCode version | `opencode v2.6.7` |
| Orca CLI | Always invoke as `"$ORCA_CLI_COMMAND"` — never bare `orca` on Linux (`/home/redblue/.config/orca/linux-orca-cli-shim/orca`) |
| Installed Orca agents | `codex` (Codex), `opencode` (OpenCode), `opencode2` (OpenCode 2), `hermes` |
| OpenCode dispatch | agent ID `opencode` via `"$ORCA_CLI_COMMAND" agent launch --agent opencode` |
| Codex dispatch | agent ID `codex` via `"$ORCA_CLI_COMMAND" agent launch --agent codex --model <id> --effort <level>` (`--effort` requires `--model`) |
| OpenCode agent files | `.opencode/agents/{coordinator,systems,builder,auditor}.md` (this repository) |

## Model registry

| Role | Model reference | Provider / route | Effort mapping |
| --- | --- | --- | --- |
| `coordinator` | `sarvam/glm5.3#high` | Sarvam Token Factory | `#high`. Never `#medium` (rejected; OpenCode refuses the variant at resolution and Sarvam returns HTTP 400 on the API). Never `#max`; the omitted variant already yields `max`. |
| `systems` | `sarvam/glm5.3` (no variant) | Sarvam Token Factory | Omitted variant = `max` on both Sarvam `/v2/chat/completions` and `/v2/responses`. Do NOT write `#max` (HTTP 400 on `/v2/responses`); never use `medium` on `glm5.3`. |
| `auditor` | `sarvam/glm5.3#high` | Sarvam Token Factory | `#high` normally. T06, T11, T12 and T13 security and migration audits run with the **omitted variant** (`sarvam/glm5.3` = `max`). |
| `builder` | `opencode/deepseek-v4.1-flash-free#high` | OpenCode direct free provider | `#high` (DeepSeek V4.1 Flash 1214). |
| `builder` fallback | `sarvam/deepseekv4.1-flash-1214#high` | Sarvam Token Factory | Rate-limit/overflow fallback ONLY, and only by an explicit Coordinator decision — never an automatic switch, and never a substitute for an unfinished Codex frontend slice. |
| Codex (GPT-6.3 Astra) | `--model gpt-6.3-astra` | Orca agent `codex` | `--effort high` (planning, T03, T10 UI) or `--effort medium` (UI build slices). Model ID verified against the local Codex install (`orca agent models` lists `gpt-6.3-astra` as its default; efforts `low`–`max`, `ultra`, `persistent`). |

### Sarvam endpoint facts (glm5.3)

- OpenCode reaches Sarvam through the OpenAI-compatible package at
  `https://api.sarvam.ai/v2`, i.e. **`/v2/chat/completions`**, not
  `/v2/responses`.
- `glm5.3` accepts reasoning efforts `low`, `high`, `max` only — there is no
  `medium`. Omitting `reasoning_effort` yields `max` on both endpoints; the
  literal string `"max"` returns HTTP 400 on `/v2/responses` (OpenCode does
  not use that endpoint, but `#max` stays forbidden by this contract anyway).
- Wire-verified on 2026-12-28 against a local echo of the catalog models:
  `sarvam/glm5.3#high` sends `"reasoning_effort": "high"`; the bare
  `sarvam/glm5.3` reference sends no `reasoning_effort` (server-side
  default `max`); `#medium` fails model resolution in OpenCode before any
  request; `opencode/deepseek-v4.1-flash-free#high` and
  `sarvam/deepseekv4.1-flash-1214#high` both resolve and send
  `"reasoning_effort": "high"`.

### `max_tokens` fix — APPLIED (pending live confirmation)

OpenCode v2.6.7 sends the output-token limit as **`max_completion_tokens`**
(from the catalog output limit) on `/v2/chat/completions` — it never sends
`max_tokens` for the `sarvam` provider by default. Sarvam's documented field
is **`max_tokens`**, which **defaults to `2048` on `glm5.3` only**, and
reasoning tokens count against it. Without the fix, every GLM 5.3 response is
effectively capped at 2048 tokens including reasoning, which high-effort
reasoning can exhaust (empty `content` with `finish_reason: "length"`).

**Applied 2026-12-28** in the global `~/.config/opencode/opencode.jsonc`:

```jsonc
"providers": {
  "sarvam": { "compatibility": { "maxTokensField": "max_tokens" } }
}
```

Wire-verified against a local echo server for both covered models:
`sarvam/glm5.3` now sends `max_tokens: 131072` and
`sarvam/deepseekv4.1-flash-1214#high` sends `max_tokens: 256000` (with
`reasoning_effort: "high"`). **Live confirmation pending**: the first normal
T04 Sarvam turn is the live check — watch `usage.completion_tokens` and
`finish_reason` for any 2048 ceiling; if seen, re-open this item.

## Task map (T03–T13)

| Task | Route |
| --- | --- |
| **T03 — Plasma Wayland platform constraints & O-01** (global shortcuts, portal capture, anchoring, always-on-top, focus, blur, permissions) | **Codex** `--effort high`. After 2 failed retries, pause and zoom out for a human decision — never loop on `xhigh`/`max`. Mandatory human gate for live portal/blur/audio testing and any `pacman` install. |
| **T04 — arXiv/EPUB/Markdown/web adapters, eligibility, Poppler portability eval** | `coordinator` writes the shared adapter trait and eligibility plan → parallel **builder** worktrees on OpenCode free `opencode/deepseek-v4.1-flash-free#high`, 1–2 adapters per fresh worktree → **auditor** (`sarvam/glm5.3#high`) plus `python3 tests/evaluation/run.py` → single human gate before merge. |
| **T05 — Headquarters UI, SVG plates, top capsule, motion** | **Codex**: `--effort high` plan, then `--effort medium` build in 2–3 slices obeying [DESIGN.md](DESIGN.md) and [src/styles/tokens.css](src/styles/tokens.css). Provide exact UI microcopy upfront. If the `/animate` motion skill is used, enforce `Minimal` / zero-overshoot GPU-only rules wherever DESIGN.md overrides ambient, secondary or staggered entrance defaults. Human gate + Orca annotated-screenshot review after each slice. |
| **T06 — Keyring, action scopes, job state machine, live Sarvam Vision OCR** | **systems** (`sarvam/glm5.3`, omitted = `max`) builds the state & security layer → **builder** (`opencode/deepseek-v4.1-flash-free#high`) writes isolated failure-injection tests → **auditor** (omitted variant = `max`). Human gate before any live credit-spending OCR run. |
| **T07 — Sarvam composition pipeline, verification, O-02, live SVG blueprint** | **systems** owns multi-pass orchestration and epistemic verification; **builder** builds isolated Sarvam API clients; **Codex** (`--effort medium`) builds the live SVG drafting blueprint UI. Human gate before every live Sarvam benchmark run. |
| **T08 — Durable edition reader, reversible beats, interactive modules, offline reopen** | **Codex** (`--effort high` plan → `--effort medium` build) owns the reader UI/UX; **systems** owns Rust edition/revision persistence; **builder** writes offline-reopen regression tests; **auditor** verifies. Human gate on the visual reading flow. |
| **T09 — Multilingual narration & hands-free thinking sessions** | **systems** owns the audio/turn/cancellation state machine; **builder** builds isolated Sarvam Speech clients; **Codex** (`--effort medium`) builds the beat-sync and quiet-cues UI. Human gate for physical microphone/headphone tests and live Sarvam Speech runs. |
| **T10 — Sketch + speech → Symbolic Graph IR → ambiguity gate → visual critique** | **systems** owns the graph-diff and multimodal pipeline; **Codex** (`--effort high`) owns the interactive SVG critique UI; **builder** adds harness fixtures. Human gate before live multimodal runs and UI review. |
| **T11 — 4-state overlay over the browser + bounded MCP research** | **builder** implements the MCP client and capture plumbing; **systems** implements prompt-injection/scope sandboxing; **Codex** (`--effort medium`) builds the 4-state Paper-in-Glass UI; **auditor** (omitted variant = `max`) runs the security audit. Human gate for the live browser Olah test. |
| **T12 — Keep card, crash-safe ephemeral cleanup, Known Ground, Kept shelf** | **systems** owns SQLite and crash-safe ephemeral cleanup; **Codex** (`--effort medium`) builds the Keep card and archival card UI; **builder** writes interruption/cleanup tests; **auditor** (omitted variant = `max`) verifies cleanup invariants. |
| **T13 — Signed AppImage, updater, latest.json, release gates** | **builder** wires CI, the updater and the automated gate suites; **Codex** (`--effort medium`) builds the frosted-glass update notification; **auditor** (omitted variant = `max`) runs the final release-gate and upgrade audit. Human gate before any tag, release or push. |

T01 and T02 are complete on `main`; nothing routes to them.

## Modality rule

Orca **annotated screenshots** may be sent to **Codex (GPT-6.3 Astra)** and
**DeepSeek 1214** only — **never to GLM 5.3**, which is text-only. Route
visual review through a Codex or DeepSeek worker, or a human gate.

## Codex Rate-Limit Policy

When a Codex worker hits its usage/session limit mid-task:

1. Do NOT retry-loop and do NOT wait idly for the reset.
2. Do NOT reassign the unfinished frontend/visual slice to GLM 5.3 or
   DeepSeek 1214.
3. Preserve the Codex worktree intact.
4. Record the exact completed slice, the remaining slice and the branch
   name in the checkpoint.
5. Pivot to any unblocked backend task on OpenCode.
6. Open an Orca Decision Gate summarizing the checkpoint so the user can
   resume Codex after reset, bank a reset, or switch to a second Codex
   account.

## Mandatory Decision Gates

Always pause and ping the user when:

1. Installing any Arch system package via `pacman`.
2. Running any live, credit-consuming Sarvam API call.
3. Completing any visual/frontend slice (Codex) or Wayland/hardware
   verification step.
4. A worker fails twice on the same issue — escalate or re-frame instead of
   retrying a third time.
5. Pushing to a remote, tagging, or publishing a release.

## Orca execution rules

- Never pass `--effort` to OpenCode workers from Orca; their effort lives in
  the agent model configuration (`.opencode/agents/*.md`).
- Pass `--effort high|medium` only to Codex workers, always together with
  `--model`.
- Never invoke bare `orca` on Linux. Always use `"$ORCA_CLI_COMMAND"`.
- Branch and commit names stay clean engineering names
  (`feat/t04-arxiv-adapter`); agent and model names never appear in them.
