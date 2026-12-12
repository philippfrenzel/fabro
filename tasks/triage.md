# Triage
Route: feature
Confidence: high
Risk: none
Build skills: incremental-implementation, test-driven-development, frontend-ui-engineering, api-and-interface-design, context-engineering
Review focus: correctness, architecture, accessibility
Reason: The task adds new behaviour across the stack: a new OpenAPI endpoint and server handler, ACP agent detection moved out of fabro-cli into a shared crate, a new settings UI section in fabro-web, and a docs update. It changes an API contract and a crate boundary in a large multi-crate repository, but touches no auth, secrets, deletions or deploys.
