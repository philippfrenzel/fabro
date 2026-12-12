# ACP run observability

- [x] Historical coverage, thought visibility and retry history decisions applied to the spec and plan.
- [x] Revised implementation plan approved.

## Stage activity

- [x] 1. Read ACP messages in stage Chat and Thread.
- [x] 2. Inspect an ACP tool call across its lifecycle.
- [x] Checkpoint. Verify the API build, web typecheck, ACP/Pebble activity replay and cursor-preserving refresh path.

## Stage plan and consumption

- [x] 3. Follow the agent's current plan.
- [x] 4a. See reported turns, tokens and cost.
- [x] 4b. See the reported context window.
- [x] Checkpoint. Compare live, terminal and retry evidence, context staleness and mixed-run totals.

## Existing runs and terminal progress

- [x] 5. Recover retained evidence for previously projected runs.
- [x] 6. Observe ACP stages in interactive and plain run progress, including attach.
- [x] Checkpoint. Verify historical recovery, cursor resume and progress through retry and failure.

## Attach and event replay

- [x] 7. Read ACP evidence in pretty event replay and follow.
- [ ] Final checkpoint. Run the spec's verification commands, compare web and CLI surfaces with the recorded fixture, and submit for correctness and architecture review.
