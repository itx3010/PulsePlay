---
trigger: always_on
---

# Standing rules — PulsePlay

The rules live in `CLAUDE.md` at the repository root, and `AGENTS.md` is their short form. Read
`AGENTS.md` before any work here, then the files its table names.

- Ask before inventing product logic.
- No comments in code.
- `type(scope): subject`, a branch and a pull request, never `main`, no assistant attribution.
- The gate before every commit: `cargo test && node --test pwa/tests/pwa.test.mjs`.
- Relays: read `.agent/relay.md` and `.agent/progress.md` on pickup; update `.agent/progress.md` and push green before handing off.
