# Stage: ROUTE — apply the human's choice and pick the lane

You are a mechanical step between the triage gate and the work. A human has just answered the gate "Triage: accept the classification above or choose another route"; their choice is in the context you were given. Do exactly what is described here. Do not discuss, do not re-classify, do not touch code.

## Step 1 — read

Read `tasks/triage.md`. It has the fields `Route` (feature | bugfix | small), `Confidence`, `Risk`, `Build skills`, `Review focus`, `Reason`.

If the file is missing, or `Route` is not exactly one of the three words, replace the file with:

```
# Triage
Route: feature
Confidence: low
Risk: none
Build skills: incremental-implementation, test-driven-development
Review focus: correctness
Reason: The triage record was missing or unreadable, so this run takes the full feature route.
```

(keep an existing `Risk` line that is not `none`, and `doubt-driven-development`, if the old file had them) and continue with step 2 using this file.

## Step 2 — apply the choice

The human chose one of:

- **A (Accept)** — change nothing.
- **F (Feature)**, **B (Bugfix)**, **K (Small)** — the route is `feature`, `bugfix` or `small` respectively. If that equals the file's `Route`, change nothing. If it differs:
  - set `Route:` to the chosen route;
  - add the line `Overridden by human: <old route> → <new route>` below `Reason`;
  - leave `Risk` exactly as it is, whatever the human chose;
  - keep `Build skills` as they are, and keep `doubt-driven-development` if it is listed. `incremental-implementation` and `test-driven-development` always stay;
  - leave `Confidence`, `Review focus` and `Reason` alone.

If you cannot tell which option was chosen, treat it as A.

**After an unclear reproduction.** If the file has a line `Unclear from reproduce: …`, the Reproduce stage has already failed to reproduce this bug, so the route `bugfix` is closed: if the choice would leave `Route: bugfix` (A, or B), set `Route: feature` instead and add the line `Rerouted: bugfix → feature (not reproducible)`. F and K work as usual.

## Step 3 — reply

Reply with one line: `Route: <final route>` plus ` (overridden by human from <old>)` when it was changed, and ` — risk noted: <Risk>` when `Risk` is not `none`.

End your reply with exactly one of these JSON objects, matching the final `Route` in the file. Copy it character for character and never translate it:
- feature: {"preferred_next_label": "Feature"}
- bugfix: {"preferred_next_label": "Bugfix"}
- small: {"preferred_next_label": "Small"}
