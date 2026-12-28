---
description: "Map code and documentation with precise citations"
mode: subagent
model: opencode/deepseek-v4.1-flash-free
steps: 15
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

Read only. Trace the requested entry points, contracts, tests and dependencies.
Use the eight-line report with compact file:line references and open questions.
Distinguish observations from assumptions. Never change files or run builds.
