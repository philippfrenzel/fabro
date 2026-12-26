# bug: the short path for one defect

```bash
fabro run bug --environment local --goal "Fix issue #41"
fabro run bug --environment local --goal "Exporting an empty list crashes with a KeyError"
```

The goal is a GitHub issue of the repository or a description of one concrete defect. The stages run on the Claude Code subscription agent (`claude-agent-acp`), so run it in the `local` environment.

## Flow

```
setup -> diagnose -> red_check -> fix -> verify -> check -> publish_gate -> open_pr -> pr_check
```

- **setup** installs the pinned skills of [obra/superpowers](https://github.com/obra/superpowers) and empties `.superpowers/run/`, where the stages hand over.
- **diagnose** reads the task, finds the root cause and commits only a failing test.
- **red_check** (script) runs that test: it must fail before anything is fixed.
- **fix** removes the proven cause and leaves the test as it is.
- **verify** compares the test with its first commit and runs the affected tests and checks.
- **check** (script) requires a clean tree, a passing verdict for exactly this code, the same test command as before and a green test.
- **publish_gate** is the only approval. "[K] Finish without a pull request" ends the run; "[P]" pushes the branch and opens a **draft** pull request. An open pull request of the same branch is reported, not duplicated.

The issue **stays open**. The pull request says `Refs #N`; a human closes the issue.

With `--auto-approve` the run takes the first option and publishes nothing.

## When a run stops

A stopped run is a **failed** run. The `stopped` stage prints the report: the reason and what is missing.

| Stops at | Cause |
|---|---|
| setup | not a Git repository, or the skills cannot be fetched |
| diagnose | issue cannot be fetched; ambiguous task; feature request; not reproducible or no automated test possible; the fix needs a change to permissions, authentication, secrets, payments, destructive migrations or deployments |
| red_check | no test command or test commit, the test is already green, or the command cannot run |
| fix | the root cause was wrong, only changing the test would pass it, or one of the sensitive changes above is needed |
| verify | an affected test or check fails or cannot be run |
| check | uncommitted changes, no passing verdict, code changed after verification, test command changed, or red test |

A stage that ends without a usable answer also goes to `stopped`. There is no retry loop from verify back to fix: start a new run with what the report says is missing.

Publishing fails the run (`pr_check`) when there is no GitHub token, the push fails or the GitHub API refuses. A repository whose origin is not on GitHub ends with the report and without a pull request. A local run uses the host's `gh` login.

## When to use a longer workflow

Use `agent-skills` or `superpowers` for several independent defects, a defect that needs a design decision, anything on the sensitive list above, or when you want an independent review, a decision record or documentation updates.

## Checking the package

```bash
fabro validate .fabro/workflows/bug/workflow.toml
bash .fabro/workflows/check-bug.sh .fabro/workflows/bug
```
