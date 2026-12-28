---
description: "Integrate complex Rust and API changes or resolve escalations"
mode: all
model: sarvam/deepseekv4.1-flash-1214#high
steps: 35
permissions:
  - { action: subagent, resource: "*", effect: deny }
  - { action: shell, resource: "git push", effect: deny }
  - { action: shell, resource: "git push *", effect: deny }
---

Follow [AGENTS.md](../../AGENTS.md) and [ORCA_ROUTING.md](../../ORCA_ROUTING.md).

Use Sarvam’s 1M-context December 14 checkpoint for complex Rust or Sarvam API wiring, multi-file integration, two-strike handoffs or free-tier throttling. Resume from the checkpoint in the assigned isolated worktree.

Verify branch and path. Stay within the Codex brief and its tests. Keep
permanent regression coverage. Never weaken, skip or delete failing tests
to force green. Record limitations in branch-local docs. Leave TASKS.md
and DECISIONS.md to the maintainer after merge.

Run the named checks. Stop and escalate after two failed attempts on the
same blocker. Preserve work and report throttling immediately. Review the
staged diff before committing locally with engineering-only branch and
commit names. Never push. Return exactly eight lines in routing order
including status, commit, files, gates and caveats.
