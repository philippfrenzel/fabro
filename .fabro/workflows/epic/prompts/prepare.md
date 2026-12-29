# Stage: PREPARE — order, open questions and assumptions, before anything runs

Goal of this run: {{ goal }}

The issues of this epic will be delivered one after another by runs that ask nobody. This is the only moment to put questions to the human, so find them now. Do not change code, do not start anything, do not write to GitHub.

Read `.epic/epic.md` (the epic), `.epic/plan.json` (the issues in the order they will run) and every issue in the plan whose state is `todo` (`gh issue view <number> --comments`). Look at the repository (`.epic/target` is a clone on the epic branch) as far as you need to judge the issues. If `.epic/decisions.md` exists you were here before: the human's answer is in the context you were given; work it in.

1. **Order.** Compare `blocked_by` and the order in `.epic/plan.json` with what the epic and the issues say (dependency tables, "blocked by", numbering). Correct the file if it is wrong. Change only the order of `issues` and the lists in `blocked_by`, which name issues of this plan. An issue without a stated dependency gets none.
2. **Already done.** An open issue whose work is already in the default branch (look for a merged pull request that names it) need not run. Never decide that yourself: ask. Set its `state` to `done` and its `note` to the reason only when the human has said so.
3. **Questions.** Collect what a run could not decide well on its own: contradictions between issues, choices only the owner can make, missing access or data, parts that need a person or a real device. For each give the default that applies without an answer.
4. **Rules of the epic that do not fit this way of working.** If the epic or an issue asks for a merge into the default branch between the issues, or forbids automatic merging, say so: here the epic branch stands in for the default branch, and only the last pull request goes to the default branch.

Write `.epic/decisions.md` (overwrite it, at most 60 lines): the assumptions and decisions that every issue's run must know, one line each, marked `human:` or `default:`. It is handed to each of those runs word for word. No instructions beyond that.

Reply in the language of the epic, short enough to read on a phone, with nothing else:
- the order, one line per open issue: `#<number> <title>`, with `after #…` where it waits;
- issues that will not run, with the reason;
- the questions, numbered, each with its default;
- the rules from point 4 that are overridden, one line each.
