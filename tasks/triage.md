# Triage
Route: feature
Confidence: high
Risk: none
Build skills: incremental-implementation, test-driven-development, api-and-interface-design, frontend-ui-engineering, context-engineering
Review focus: correctness, architecture
Reason: This adds new behaviour across several layers: folding Petri's kind="acp" progress envelopes and acp.* stage metrics into the fabro-petri run projection, new OpenAPI schema fields, new web stage views (tool calls, messages, plan, tokens/cost/context) and CLI progress output. It changes the API contract and UI in a large multi-crate repository and leaves design questions open (shape of the projected ACP data, chunk aggregation), so it is a feature; Petri itself stays untouched and the session/new model name is only noted as a follow-up.
