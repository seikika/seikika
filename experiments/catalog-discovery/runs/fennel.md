Verify the installed connector binary against the requested record kind before relying on a targeted refresh. Run `seikika connector test --portal .seikika --name <connector> -- <binary>` and inspect which kind it exercised.

The `meta-connector` card checks that every declared kind has a mapping, the connector has at least one retained fixture record, every kind has a freshness bound, and every kind declares `external_ids`. Gold establishes those configuration facts. The portal fixtures expect gold for `surfaces` and identify `assessment` as missing refresh coverage for `workspace`. The saved `refreshable` review fails both intent and resistance to gaming because a declaration can pass without runtime support. (`packages/meta-scoring/fragments/catalog.yaml:877–944`, `.seikika/tests/standards.test.yaml:946–969`, `.seikika/assessments/rule-quality/rule/seikika/meta-connector/refreshable.yaml:8–27`)

I’d rely on the requested kind after observing a known ID return only its record, an unknown ID produce `not_found`, and the exchange complete. The kit can sample another kind, check only a missing ID, or skip scoped refresh. Runtime behavior for the requested kind remains unverified. (`crates/seikika-connect/src/conformance.rs:333–412`)

Eight desk commands. Two broad searches hit the output cap.
