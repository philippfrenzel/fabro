# Subscription CLI agents in Settings

See [plan.md](plan.md) for acceptance criteria, dependencies and verification commands.

## Doctor and API

- [x] 1. Preserve the doctor report through shared detection.
- [x] 2. Serve ACP installation status to authenticated clients.
- [x] Checkpoint after tasks 1–2. Build CLI and server, pass Rust and OpenAPI conformance tests, compare live API status against doctor on the same fixture PATH, and verify demo isolation.

## Settings and documentation

- [x] 3. Render the subscription agents in Settings.
- [ ] 4. Document the operator setup path.
- [ ] Checkpoint after tasks 3–4. Pass Rust and web checks, verify the Settings flow across desktop, narrow, error and demo states, and review the guide against the shipped behavior.
