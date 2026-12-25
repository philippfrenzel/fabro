# Documentation: mandatory workspace cleanup (#38)

## ADR outcome

Accepted at the ADR gate. `docs/decisions/0001-mandatory-pre-workflow-workspace-cleanup.md` and `docs/decisions/0002-isolate-versioned-handover-files-with-sparse-checkout.md` are now `Accepted` (1b007e7). They supersede no older ADR. In ADR 0001 the note on Q1 to Q3 now says what each question asked, so it reads without `tasks/questions.md`.

## Updated docs (3e762e5)

The Build and Fix stages had already documented the change in `checkpoints.mdx`, `failures.mdx`, `observability.mdx`, `run-configuration.mdx`, `events-strategy.md` and the API spec. I checked those texts against the code and changed:

- `docs/public/execution/run-configuration.mdx`, `docs/public/agents/outputs.mdx`: both said nothing is collected without `include`. Versions of the handover files are always stored as artifacts.
- `docs/public/execution/checkpoints.mdx`: where to retrieve a hidden file's saved version, what counts as the same project (a run with no target has none), files over 10 MB block as unsafe, corrected link anchor.
- `docs/public/execution/failures.mdx`: `unsafe_path` also covers files over 10 MB; `source_run_active` and `conflicting_provenance` described as the code decides them.
- `docs/public/agents/hooks.mdx`: `sandbox_ready` hooks run before the cleanup.
- `docs/public/changelog/2026-12-25.mdx` (new, linked in `docs/public/docs.json`): the feature and, as a breaking change, the blocked start with migration steps. The date is today's; adjust it if the merge falls on another day. The changelog skill's watermark is unchanged.
- `lib/components/fabro-petri/README.md`, `VIEWS.md`: the `cleanup` module, its two platform records and its tests.
- `AGENTS.md` (`CLAUDE.md` links to it): where ADRs live and when to read these two.

Checks: `cargo dev docs check` passes, `docs.json` parses, and the pages linked from the touched docs exist except three generated API reference pages, which have no file to check. The Mintlify site was not built.

## Removed files

None. The repository has no working files from earlier runs: everything under `tasks/` and `SPEC.md` was written by this run.

## Can't tell, or left open

- `docs/public/api-reference/fabro-api.yaml`: the description of `workspace.cleanup` entries leaves out the optional `fingerprint` field. Not changed, because the generated TypeScript client repeats that text and would have to be regenerated.
- `SPEC.md` describes only this change, so it is obsolete once #38 is merged. Kept because the ship stages still read it.
- **Before or right after the merge:** if this run's `tasks/*.md` reach `main`, the first run on the updated Fabro may block on them with `no_provenance`. Remove them from `main` once the pull request no longer needs them.
