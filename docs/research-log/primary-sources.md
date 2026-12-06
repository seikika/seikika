# Primary sources read locally (not just via search)

| Source | Used for |
|---|---|
| `backstage/backstage` docs (`life-of-an-entity`, `descriptor-format`, `faq`, `ai/mcp-actions`, `ai/ai-in-the-catalog`, templates, TechDocs, search, well-known annotations) | [research.md](../research.md), authority/ownership semantics |
| `port-labs/terraform-provider-port-labs` resource docs (blueprint, scorecard, action) | Port data model, actions, timers, `upsert_entity_method` |
| `port-labs/ocean` source (~61k lines): mapping models, `sync_raw`, deletion threshold, incremental strategies, probes, identity propagation, actions, webhooks, the **lakehouse client** | [ocean.md](../ocean.md), [design/context-lake.md](../design/context-lake.md) |
| `openfga/openfga.dev` docs, `openfga/language` grammar and tests, `openfga/openfga` `assets/tests` corpus and `pkg/server` + `pkg/storage` | [authorization.md](../authorization.md) |
| `zvectorlabs/authz-core` | Rust ReBAC landscape |
| `cartography-cncf/cartography` README | Security graph landscape |
| `feldera/feldera` LICENSE and `crates/dbsp` | DBSP licence (MIT) and capabilities |
| `TimelyDataflow/differential-dataflow`, `salsa-rs/salsa` licences | IVM landscape |
| `dbos-inc/dbos-transact-rust` README | Durable execution |
| `agentplugins/agent-plugins-spec` (1.0.0, 1.1.0 draft, schemas, maintainers) and `agentskills/agentskills` (spec, `skills-ref`) | [design/agent-plugins.md](../design/agent-plugins.md) |
| `rust-lang/rust-project-goals` 2026 "Fast Builds" | [design/developer-velocity.md](../design/developer-velocity.md) |
| GitHub changelog 2026-10-13 (via the `forks-felickz/github-changelog-reader` mirror issue) and `github/roadmap#1376` | [examples/approved-github-apps.md](../examples/approved-github-apps.md) |
| Competitor READMEs: Frontkeep, OpsCat, Lekton, Decathlon idp-core, Backline, ForgePortal, Torii, Clutch, Harmonix, Portway, Junction, Cortex engrams | [research.md](../research.md) §5 |
