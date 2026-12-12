### Q1 — Historical ACP runs
Question: Should runs that were already projected before this release show their retained ACP activity and metrics?
Why it matters: Supporting existing runs requires refreshing caught-up projections while preserving event cursors.
Options:
- A) Include existing runs when their ACP source records are retained.
- B) Show ACP details only for stages first projected after the release.
Default: A — Existing runs gain ACP details when their source records are retained.

### Q2 — Agent thought visibility
Question: Where should recorded agent thought text appear in the stage and CLI views?
Why it matters: Thought text can be long, and this choice determines whether readers encounter it during routine monitoring.
Options:
- A) Make it expandable in the web stage view and omit it from normal readable CLI output.
- B) Display it inline in the web thread and readable CLI progress.
- C) Keep it accessible through the existing raw event stream only.
Default: A — Thought text is available on demand in the stage view.

### Q3 — Retry history
Question: Should the web stage view let users inspect individual failed attempts after a retry starts?
Why it matters: Browsing earlier attempts requires per-attempt projection data and a stage UI control for switching attempts.
Options:
- A) Show the latest attempt in the stage view and retain earlier attempts in the event stream.
- B) Let users select earlier attempts in the stage view, including their activity and metrics.
Default: A — The stage view follows the latest attempt.
