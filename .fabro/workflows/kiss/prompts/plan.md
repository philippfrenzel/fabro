# Stage: PLAN — small steps, each with its test

Goal of this run: {{ goal }}

Read `.kiss/analysis.md`. Write `.kiss/plan.md` (overwrite it): an ordered list of small steps that together meet every acceptance criterion. For each step give:

- what changes, with the files;
- the test that proves it (written before the code where that is possible);
- which acceptance criteria it covers.

Add a last step for the documentation the change affects (user-facing docs, README, an ADR only if the project records decisions of this size as ADRs) and a check that every acceptance criterion is mapped to at least one step.

Keep it simple: no abstraction the task does not need, no refactoring beyond what the change requires, reuse what the repository already has. Do not change code in this stage. Reply with the plan's step list.
