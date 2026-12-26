ADR: not needed

## Criteria Evaluation

None of the ADR criteria (1–8) apply to this change. Adding `.fabro/workflows/bugfix/` implements a standalone workflow package within existing repository conventions without changing the Rust engine, HTTP API, CLI, database schema, dependencies, or existing workflows.

| Criterion | Applies? | Evidence |
|---|---|---|
| 1. Dependencies | No | `.fabro/workflows/bugfix/workflow.fabro` reuses the existing `obra/superpowers` skill repository at the exact same pinned commit (`522986dabe61efd8bee711a6ffe30df679cf6195` in `~/.superpowers-skills`) as `.fabro/workflows/superpowers/workflow.fabro`, along with `claude-agent-acp`, `python3`, and the GitHub REST API already used by `superpowers` and `agent-skills`. |
| 2. Data | No | No database table, schema migration, or shared export format is added. Run-local temporary files live under `.bugfix/run/`, excluded via `.git/info/exclude` in `.fabro/workflows/bugfix/workflow.fabro` (mirroring `.superpowers/run/`). |
| 3. Interfaces | No | No HTTP endpoint, event schema, CLI command/flag, configuration schema, or plugin contract is added or broken. `.fabro/workflows/bugfix/workflow.toml` uses existing `[workflow]`, `[run.pull_request]`, and `[run.integrations.github.permissions]` settings via Fabro's existing `.fabro/workflows/` discovery; the only Rust file changed is the `fabro-dot` checked-in workflow snapshot (`lib/components/fabro-dot/src/snapshots/fabro_dot__tests__checked_in_workflows_keep_their_shape_and_references.snap`). |
| 4. Security and privacy | No | Uses the existing GitHub token permission scope (`issues = "read"`, `pull_requests = "write"`, `contents = "read"` in `.fabro/workflows/bugfix/workflow.toml`) and isolated `python3 -I` execution in `.fabro/workflows/bugfix/prompts/finish.md`; no change to platform authentication, authorization, or secret handling. |
| 5. Infrastructure and operations | No | No changes to hosting, deployment, environments, CI/CD, monitoring, or scaling. |
| 6. Structure | No | No new module/service boundary or cross-cutting pattern that other parts of the codebase must follow. Existing workflows (`superpowers`, `agent-skills`), the Rust crates, and Slack integration are untouched (`tasks/plan.md`). |
| 7. Deviation | No | Conforms to `docs/decisions/0001-mandatory-pre-workflow-workspace-cleanup.md` and `docs/decisions/0002-isolate-versioned-handover-files-with-sparse-checkout.md` (does not delete under `tasks/`), and follows the existing `.fabro/workflows/` publication pattern (`[run.pull_request] enabled = false` with repository PR template draft PR in `.fabro/workflows/bugfix/workflow.toml` and `prompts/finish.md`). |
| 8. Trade-off | No | The design choices in `SPEC.md` and `tasks/plan.md` (standalone `bugfix` workflow, draft PR with `Refs #N`, unattended execution without human gates, `on_failure="exit"`, `confirm` script node) are local to `.fabro/workflows/bugfix/` and `.fabro/workflows/check-bugfix.sh`, and can be revised or removed later without engine, API, or data-migration cost. |

## ADRs Written

- None.
