# Stage: ROADMAP — cut the milestone into demoable vertical slices

Goal of this run: {{ goal }}

**This stage runs unattended inside a Fabro workflow.** There is no human in this conversation; humans answer only at the workflow's gates. Never stop to ask or wait: make a reasonable assumption, write it down where this prompt says, and go on. Do not create git worktrees or switch branches: Fabro already runs you on an isolated run branch.

**The run's memory is `.gsd-run/`.** Stages do not share a conversation: each one starts fresh and learns what happened only from these files and from git. Git ignores this directory, so nothing in it is ever committed. Layout:
- `CONTEXT.md` — what is wanted (Discuss), `questions.md` / `answers.md` — the interview
- `ROADMAP.md` — the slices, each `- [ ] S<nn> — <title>` and `[x]` once complete
- `STATE.md` — the current slice and task, one line each
- `DECISIONS.md` — the decisions register, append-only: `D<nnn> — <decision> — <why> — <slice>`
- `slices/S<nn>/PLAN.md` — the slice's tasks, each `- [ ] T<nn> — <title>` and `[x]` once done
- `slices/S<nn>/T<nn>-SUMMARY.md`, `slices/S<nn>/SUMMARY.md`, `slices/S<nn>/UAT.md`
- `verify.md`, `VALIDATION.md`, `MILESTONE.md`, `pr-body.md`

The human approved `.gsd-run/CONTEXT.md` (with the interview answers in `.gsd-run/answers.md`, if any). Read both, and `.gsd-run/DECISIONS.md`. Then explore the code the context names, enough to ground every slice in real modules, conventions and seams. Do not write code in this stage.

If `.gsd-run/ROADMAP.md` already exists, you are here because the human typed feedback at the roadmap gate (it is in the context you were given): revise the roadmap accordingly and say in your reply what you changed.

## Questions to answer before you cut

- What must be proven first, because everything else depends on it or because it is the most uncertain?
- Which existing patterns and modules does the work reuse?
- Which boundaries between slices matter (an API, a data shape, a file format, an integration path)?
- Which constraints does the existing code impose, and which known failure modes should shape the order?
- Does every `must` requirement have a credible path?

## Rules for slices

- **Vertical and demoable.** Each slice ships real behaviour that can be shown through the product's surface: UI, CLI, API call, a test against the public interface. No foundation-only slices unless the foundation is itself the product surface.
- **Risk first means proof first.** The earliest slices ship real behaviour through the uncertain paths, not spikes or validation-only slices.
- **Right-sized.** As many slices as the work needs, between 1 and 8. A small or single-file change is one slice.
- **Truthful demo lines.** Each slice says what it proves and how; if the proof is test-only, say so.
- **Every requirement owned.** Each `must` requirement has exactly one owning slice; supporting slices are allowed. A requirement with no credible path is listed under `## Gaps`, never silently dropped.
- If several runtime boundaries are involved, one slice proves them together through the real entry point.

## Write `.gsd-run/ROADMAP.md` (overwrite)

```
# Roadmap — <milestone title>

Vision: <one or two sentences: what is true when the milestone is done>

## Slices
- [ ] S01 — <title>
  Risk: high | medium | low · Depends: - | S0x
  Goal: <what this slice delivers>
  Demo: <what can be shown afterwards, and how>
  Requirements: R01, R03 (owner) · R05 (supporting)

## Success criteria
- <milestone-level, checkable>

## Boundary map
- S01 produces <artifact or contract> → consumed by S02
(or the single line `No cross-slice boundaries.`)

## Requirement coverage
| Requirement | Owner | Supporting |

## Gaps
(requirements with no credible path, with the reason; or `None.`)
```

Then write `.gsd-run/STATE.md` with the two lines `Slice: none` and `Task: none`, and append to `.gsd-run/DECISIONS.md` (create it with `# Decisions` if missing) every structural decision you took: slice order, technology choices, scope exclusions.

## Report

Reply, in the language the goal is written in, with the roadmap as the human should read it at the gate: the vision, the slices in order with risk, goal and demo line, the success criteria, the coverage table and any gaps, and in two or three sentences why this order (risk, dependencies, verification strategy). Then the line:

`A approve and plan the first slice · free text = feedback, the roadmap is written again`
