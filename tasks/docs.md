# Documentation: short bugfix workflow (#41)

## ADR outcome

None. `tasks/adr.md` says "not needed", so there was no ADR to accept or remove. ADR 0001 and ADR 0002 keep their status `Accepted`.

## Updated (af0320e)

- `AGENTS.md` (`CLAUDE.md` is a symlink to it): new section "Repository workflows". It covers when to use `bugfix`, where it stops, how to approve a risky fix, how the draft PR works, the skill pin shared with `superpowers`, the two check scripts (CI runs neither) and the `fabro-dot` snapshot.
- `docs/decisions/0001-…` and `docs/decisions/0002-…`: they cited `SPEC.md` for the requirements of #38, but that file now describes #41. They now name the spec of #38 at commit `ff5eab8`. The decisions are unchanged.

Not changed, on purpose:

- `docs/public/`: it does not describe this repository's own workflows.
- Changelog: it lists changes to the product, and `bugfix` is not part of the product.

## Removed (5465fec)

- `SPEC-cleanup-38.md`: the spec of the workspace cleanup. This run's spec stage had moved it unchanged from `SPEC.md` on `main`. Issue #38 is closed and PR #39 is merged. What stays valid is in ADR 0001, ADR 0002 and `docs/public/execution/` (`checkpoints.mdx`, `failures.mdx`, `run-configuration.mdx`). The full text remains in history: `git show ff5eab8:SPEC.md`.

No other run artifacts from earlier runs are tracked, and no file is hidden with skip-worktree.

## Can't tell

- `.chisel/cartography/codebase-map.md` and `.json`: a generated map of the codebase. I did not check whether it is current, and left it as it is.

## For the human

- `SPEC.md` and `tasks/` belong to this run and stay for the ship stages. `SPEC.md` describes only #41, so it is obsolete once this is merged.
- Remove the `tasks/` files from `main` after the merge if their origin is not recorded: the workspace cleanup blocks new runs on such files, as happened after #39 (`1521e81`).
- `AGENTS.md` contains the block from "Docker image" to "Architecture" twice. This was there before this run, and I left it alone.

## Checks

- `fabro validate bugfix`: `Validation: OK`, with the two known `ignored` warnings.
- `bash .fabro/workflows/check-bugfix.sh .fabro/workflows/bugfix`: exit 0.
- `git diff --check`: exit 0.
- No production code or tests changed in this stage, so the Rust tests were not run again.
