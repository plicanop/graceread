# GraceRead V1 — Quality-First Hybrid routing

This contract governs the 30 December 2026 hackathon sprint. Read
[AGENTS.md](AGENTS.md) and the [task register](TASKS.md) before accepting work.
Only the routes below are authorised. The previous model is permanently
retired from all roles, defaults and fallbacks.

## Roles

| Role | Model | Mode / steps | Responsibility |
| --- | --- | --- | --- |
| Codex | `gpt-6.3-astra` | At most two concurrent threads | Architect, UI Craft Lead (especially T05 and T11), final pre-merge gate |
| [dispatch](.opencode/agents/dispatch.md) | `sarvam/deepseekv4.1-flash-1214#high` | primary / 25 | Optional read-only lead for 2–3 parallel T06–T10 slices |
| [scout](.opencode/agents/scout.md) | `opencode/deepseek-v4.1-flash-free` | subagent / 15 | Read-only file:line map and open questions |
| [builder](.opencode/agents/builder.md) | `opencode/deepseek-v4.1-flash-free#high` | all / 35 | Default for bounded single-module changes and tests |
| [builder-pro](.opencode/agents/builder-pro.md) | `sarvam/deepseekv4.1-flash-1214#high` | all / 35 | Complex Rust, Sarvam wiring, integration, two-strike handoffs and free-tier throttling |
| [auditor](.opencode/agents/auditor.md) | `sarvam/deepseekv4.1-flash-1214#high` | subagent / 25 | Independent read-only diff review before Codex |

On Linux use `"$ORCA_CLI_COMMAND"` for Orca. Launch Codex with
`agent launch --agent codex --model gpt-6.3-astra --effort medium`.
Reserve `high` for UI, Wayland, complex Rust or bugs after two failed attempts.
Never use `xhigh`. For `agent launch --agent opencode`, select the named
project agent and verify the worktree. Never pass Orca effort flags to
OpenCode. Only dispatch can delegate among these roles. Never use shell
to bypass flat delegation, edit restrictions or push denials.

OpenCode v2.6.7 lists both base IDs via `opencode models`. Check variants
in the project-scoped `/api/model` catalog and bindings via `opencode debug agents`.
The [project config](opencode.jsonc) preserves the Sarvam `max_tokens`
field mapping from `497a79f`. On the December 14 checkpoint, budget at most
900,000 input tokens including tools and 131,072 output tokens including
reasoning. This leaves 17,504 tokens within 1,048,576. Start fresh before
overflow. Treat empty or truncated output as incomplete. Catalog checks
cannot establish live completion quality.

## Milestone lifecycle

1. **Codex contract burst.** Write `docs/tXX-brief.md` with scope, ownership,
   exact gates and acceptance criteria. Commit the shared trait/type seam
   and permanent tests observed failing for the intended reason on a common
   integration base. Specify UI copy and [design constraints](DESIGN.md).
2. **Worktree sprint.** Prepare a fresh branch and separate worktree per
   slice. Confirm paths and non-overlapping ownership. Use builder directly
   for one small slice or optional dispatch for 2–3. Route complex work to
   builder-pro. On throttling checkpoint immediately. After two failures on
   one blocker stop, record both attempts and escalate through a Decision Gate.
   Never weaken, skip or delete tests to pass. Use engineering-only branch
   and commit names. Wait for final idle completion and verify each report
   against Git. An async session ID confirms launch only.
3. **Two-stage audit.** The maintainer assembles parallel commits on an
   integration branch based on current main. Have auditor inspect each
   candidate from `git merge-base main HEAD` through HEAD and check test
   evidence for that hash. Require itemized PASS with file:line citations.
   Dispatch (or the maintainer for a single slice) independently runs the
   applicable [release gates](TASKS.md#release-gates) on the integrated tip.
   Codex then briefly reviews the diff, contracts and evidence. Recheck any
   changed tip. Only then present the summary and open the pre-merge Decision Gate.
4. **Local landing.** After approval, verify clean main and run
   `git merge --ff-only <reviewed-tip>`. If main advanced incompatibly,
   reintegrate and repeat review. Immediately record results, handoffs and
   durable decisions in TASKS.md and DECISIONS.md on main, then remove only
   clean, merged worktrees. Never force cleanup or push.

**Branch-local honesty.** Before merge require accurate implementation docs,
contracts, test results and explicit deferral notes on the branch. A hidden
gap fails audit. Pending main register updates alone never fail audit.
The main maintainer alone writes those registers after merge.

### Worker report

Return exactly eight lines. Use `n/a` where inapplicable. Scout puts its
map under files and questions under caveats. Auditor puts compact itemized
PASS/FAIL findings with citations under gates and caveats.

```text
status: PASS | FAIL | BLOCKED
branch: name and worktree
commit: full SHA
files: changed or inspected paths
tests: commands and observed outcomes
gates: individual results and evidence
caveats: gaps, deferrals or blockers
next: handoff or required decision
```

## Ownership and decision gates

- Codex owns T05 headquarters including the [T04 text handoff](TASKS.md#t04-source-adapters-and-evaluation),
  T11 Wayland and overlay UI, and visual work throughout. Review annotated
  screenshots with the owner after each visual slice.
- For T06–T10 use builder-pro for authorisation/jobs, composition, edition
  persistence, audio cancellation and sketch graph integration. Use builder
  for isolated modules, fixtures and regression tests. Apply the same split
  to T11 research boundaries, T12 cleanup and T13 packaging.
- On Codex limits preserve the worktree and record branch, completed work and
  remaining scope. Open an Orca Decision Gate for resumption or account choice.
  Continue independent backend work without retry loops or transferring UI.
- Pause for owner approval before system package installs, live paid calls,
  portal, blur, browser or hardware trials, and any merge, tag or release.
  Report desktop results for human review. Push requires separate explicit
  authorisation and stays denied to OpenCode agents.

## December 30 budget

The friend's ₹1,000 Sarvam key funds both categories. Track actual spend
against each estimate. Confirm scope and budget before paid work, including
paid agents. Stop for approval before exceeding an allocation. Keep credentials
outside the repository. Leave the owner's ₹119 reserve untouched for the
post-hackathon demo.

| Allocation | Controls |
| --- | --- |
| ₹350–₹450 for T06–T12 live product APIs | Slice Document AI fixtures to 2–5 pages. Use Bulbul v4 Flash, exclude v3 and close Dictate sockets immediately when idle. |
| ₹200–₹350 for high-leverage engineering | Use the Sarvam checkpoint only for dispatch, auditor and builder-pro. Keep mapping and routine implementation on the free tier. |

These estimates grant no consent. Read Directly always costs zero AI credits.
