# Capability map for ACP run observability

| Module ID | Responsibility | Depends on |
| --- | --- | --- |
| acp-projection | Interpret recorded ACP activity and metrics, maintain stage state, and correlate recorded tool calls | Existing Petri records |
| acp-api | Specify and serve the projection and context snapshot through the existing run API | acp-projection |
| acp-web | Display ACP activity and usage in the existing Fabro run and stage views | acp-api |
| acp-cli | Render ACP progress and final metrics in the CLI | acp-projection decoding and existing run stream |

Agree on the source and consumer boundaries first. Write the OpenAPI contract before implementing the projection or changing generated clients. Implement the shared decoding and projection, wire and verify the API, then verify the web and CLI consumers. The CLI can proceed once shared decoding is available.

[SPEC.md](../SPEC.md) specifies these four capabilities for the DEFINE approval gate.
