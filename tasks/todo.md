# ACP run observability

- [ ] Implementation plan approved and the decisions in questions.md applied.

## Stage activity

- [ ] 1. Read ACP messages in stage Chat and Thread.
- [ ] 2. Inspect an ACP tool call across its lifecycle.
- [ ] Checkpoint. Verify the API build, web typecheck, ACP/Pebble activity replay and cursor-preserving refresh path.

## Stage plan and consumption

- [ ] 3. Follow the agent's current plan.
- [ ] 4. See reported context, turns, tokens and cost.
- [ ] Checkpoint. Compare live, terminal and retry evidence, context staleness and mixed-run totals.

## Existing runs and terminal progress

- [ ] 5. Recover retained evidence for previously projected runs under the approved history policy.
- [ ] 6. Observe ACP stages in interactive and plain run progress.
- [ ] Checkpoint. Verify the approved historical boundary, cursor resume and progress through retry and failure.

## Attach and event replay

- [ ] 7. Read ACP evidence in attach and event replay.
- [ ] Final checkpoint. Run the spec's verification commands, compare web and CLI surfaces with the recorded fixture, and submit for correctness and architecture review.
