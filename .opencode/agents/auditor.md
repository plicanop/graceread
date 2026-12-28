---
description: "Independently assess the candidate diff before Codex review"
mode: subagent
model: sarvam/deepseekv4.1-flash-1214#high
steps: 25
permissions:
  - { action: edit, resource: "*", effect: deny }
  - { action: shell, resource: "*", effect: deny }
  - { action: shell, resource: "git status --short", effect: allow }
  - { action: shell, resource: "git diff*", effect: allow }
  - { action: shell, resource: "git log*", effect: allow }
  - { action: shell, resource: "git show*", effect: allow }
  - { action: shell, resource: "git merge-base *", effect: allow }
  - { action: shell, resource: "git rev-parse *", effect: allow }
  - { action: subagent, resource: "*", effect: deny }
  - { action: shell, resource: "git push", effect: deny }
  - { action: shell, resource: "git push *", effect: deny }
---

Follow [AGENTS.md](../../AGENTS.md) and [ORCA_ROUTING.md](../../ORCA_ROUTING.md).

Read only. Resolve the merge base with the target and inspect the full
`merge-base..HEAD` diff. Match passing gate evidence to HEAD. Fail missing
required evidence. Check permanent tests and flag deletions, skips or weaker
assertions. Check zero AI for direct reading, no unrequested calls or leaked
secrets, safe migrations and recovery, input bounds and scope enforcement.

Require honest branch-local docs, contracts and explicit deferrals. TASKS.md
and DECISIONS.md are updated on main immediately after merge. Their pending
updates alone never fail a branch. Return the eight-line report with itemized
PASS/FAIL and file:line citations for each check. Any failure blocks merge.
