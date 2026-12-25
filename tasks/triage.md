# Triage
Route: feature
Confidence: high
Risk: Automatic deletion of files in run workspaces; a misclassified artifact could destroy ADRs, specs, tracked documentation or uncommitted user changes
Build skills: incremental-implementation, test-driven-development, api-and-interface-design, doubt-driven-development, context-engineering
Review focus: correctness, architecture, security
Reason: Issue #38 asks for a new, mandatory cleanup step enforced for every workflow, with provenance rules, protected paths and blocking on conflicts, which needs design decisions across the run hooks, configuration and run evidence. It deletes files automatically, so the risk lock applies.
