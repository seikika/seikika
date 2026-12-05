---
"seikika": minor
---

Connector protocol v1 gains optional features, negotiated through a `welcome` message the portal sends after `register`. Connectors can open their own commands (`open`), keep a connector-wide cursor (`connector_state`), ask for a retry (`retry`), number HTTP batches with `Seikika-Instance` and `Seikika-Batch` so each applies once and in order (`batch_sequence`), and report `progress`. A connector uses a feature only after `welcome` lists it, so v0.5.0 connectors and portals keep working unchanged. The rules now live in the new I/O-free `seikika-connect-core` crate, which `seikika-connect` depends on and which also powers the browser connector sandbox on the docs site. Credentials stay out of the protocol: a connector that rotates a token stores it itself.
