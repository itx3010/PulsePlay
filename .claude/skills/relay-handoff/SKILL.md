---
name: relay-handoff
description: "Context hygiene and multi-session relay handoff protocol for PulsePlay. Load when a session is getting long, when the usage-relay hook fires, or when picking up a relayed chat."
---

# Relay and Context Handoff

Long-running work continues from repository state, not conversation history. When a session nears
its context or account quota limit — or when handing off an overnight relay — leave the repo clean
and write a handoff the next session can execute from immediately without guessing.

## 1. The four scratch files in `.agent/` (gitignored, shared across worktrees)

- **`.agent/relay.md`** — standing orders for an active multi-session or overnight relay: the
  overall goal, guardrails, account/branch rules, and stop condition.
- **`.agent/progress.md`** — live handoff state written before every relay or session stop:
  1. Done and merged (commits/PRs)
  2. Open PRs and their CI status
  3. Current branch, worktree path, and clean/dirty state
  4. Exact verification commands run and their results
  5. Exact next step (concrete file/command/goal — never vague)
  6. Traps discovered in this session
- **`.agent/todo.md`** — unrelated issues spotted along the way (dated).
- **`.agent/decisions.md`** — engineering or product choices made during the work, with who decided.

`.agent/` is shared with every worktree via `worktree-ready.mjs` and `scripts/new-worktree.mjs`.
It is staging state, never the only permanent record: when work lands, move durable architecture
notes and traps to `HANDOVER.md` and remaining work to `NEXT_STEPS.md`.

## 2. Picking up a relay

Read in this order before editing anything:

1. `.agent/relay.md` (if present)
2. `.agent/progress.md` (if present)
3. `CLAUDE.md` and `HANDOVER.md` §4 (traps)
4. `git status` and `git log -n 5 --oneline`

Verify any inherited claim that looks stale rather than repeating it blindly.

## 3. Handing off when `usage-relay` fires (or context grows large)

1. Finish only the current small unit — do not start a new feature.
2. Run the verification gate (`cargo test && node --test pwa/tests/pwa.test.mjs`, plus platform
   tests if you touched `android/` or `ios/`).
3. Commit and push finished work on your feature branch; leave nothing uncommitted.
4. Update `.agent/progress.md` with the six items in §1 and move any landed traps to `HANDOVER.md`.
5. Follow the `usage-relay` hook orders to launch the next thread on the recommended account (or
   schedule a resume if all accounts are near limit), unwatching any watched PRs before ending.
