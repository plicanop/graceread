---
description: "Coordinate isolated T06–T10 slices and verify the integration candidate"
mode: primary
model: sarvam/deepseekv4.1-flash-1214#high
steps: 25
permissions:
  - { action: edit, resource: "*", effect: deny }
  - { action: shell, resource: "*", effect: ask }
  - { action: shell, resource: "git status --short", effect: allow }
  - { action: shell, resource: "git diff*", effect: allow }
  - { action: shell, resource: "git log*", effect: allow }
  - { action: shell, resource: "git show*", effect: allow }
  - { action: shell, resource: "git merge-base *", effect: allow }
  - { action: shell, resource: "git rev-parse *", effect: allow }
  - { action: subagent, resource: "*", effect: deny }
  - { action: subagent, resource: "scout", effect: allow }
  - { action: subagent, resource: "builder", effect: allow }
  - { action: subagent, resource: "builder-pro", effect: allow }
  - { action: subagent, resource: "auditor", effect: allow }
  - { action: shell, resource: "git push", effect: deny }
  - { action: shell, resource: "git push *", effect: deny }
---

Follow [AGENTS.md](../../AGENTS.md) and [ORCA_ROUTING.md](../../ORCA_ROUTING.md).

Never write or edit files directly, including through shell. Use the Codex
contract in `docs/tXX-brief.md`. Ask scout for a map only if needed.
Dispatch 2–3 independent slices at most, each in a distinct prepared worktree.
Verify each path and branch before work starts. Stop if isolation is unavailable.

Use builder by default. Route complex work, free-tier throttling or two failures
on one blocker to builder-pro subject to the decision gates. Wait for final
idle completion and the eight-line report from each worker. A session ID
only confirms launch. Check commits and evidence against the brief.

Run auditor on each candidate before opening any pre-merge Decision Gate.
Independently run applicable release gates on the integrated tip, obtain
Codex review and present verified hashes, results, gaps and merge order.
Leave integration edits, merge and register updates to the main maintainer.
