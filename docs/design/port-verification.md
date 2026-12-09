# Port compatibility requirements and verification

*Status: Automated verification runs with synthetic Port data. Live Port verification awaits a disposable account.*

Use this checklist to review the Seikika box that carries the Port connector, Port surface, and assessment package. It covers the maintainer and operator work needed to establish compatibility. [Capability diagrams](https://seikika.com/connectors/port/capabilities/) · [Operator example](../../examples/port-federation/README.md)

| Requirement | Acceptance criteria and evidence |
| --- | --- |
| Read a Port software catalog | Follow blueprint pagination, preserve identifiers, properties and relations, and refresh individual entities. A broken or incomplete traversal must leave the prior catalog intact. [Connector contract tests](../../crates/seikika-connector-port/tests/contract.rs) |
| Federate several installations | Read two accounts with overlapping IDs and separate credentials. Publish distinct entities, route each account's action to its own endpoint, and wait for both upstream runs. [Two-account acceptance](../../crates/seikika-connector-port/tests/contract.rs) |
| Project Port into Backstage | Map Port services into Seikika Components and retrieve them from the Backstage Catalog API in the served example. [Example manifest](../../examples/port-federation/seikika.yaml) |
| Delegate self-service safely | Validate the live action and target at preview. Bind the confirmed effect and inputs. Handle legacy action and workflow status. Keep a durable reservation across a restart or uncertain response. [Action tests](../../crates/seikika-connector-port/tests/contract.rs) |
| Serve a Port-compatible view | Read blueprints and entities through Port routes. Exercise paging, search, field projection, and the read-only boundary. Enforce Seikika visibility on resources, properties, and relations. [Surface tests](../../crates/seikika-surface-port/tests/catalog.rs) |
| Authenticate Port-style clients | Require the enrolled credentials and a bounded JSON exchange. Bind the issued token to one mount, expiration, and configured catalog identity. [Exchange implementation and tests](../../crates/seikika-api/src/surfaces/exchange.rs) · [Surface tests](../../crates/seikika-surface-port/tests/catalog.rs) |
| Score the Port implementation | Evaluate entity ownership, blueprint requirements, action configuration, and native scorecard rule documentation using independent Seikika standards. Show passing and failing examples in the report. [Package fixtures](../../packages/port/tests/standards.test.yaml) |
| Publish scores inside Port | Preview the rows. Apply only from a complete live report. Upsert the configured installation's rows into the assessment blueprint and verify the same entities survive repeat publication. [Publisher](../../crates/seikika-connector-port/src/publish.rs) · [Acceptance test](../../crates/seikika-connector-port/tests/contract.rs) |
| Prepare a live Oracle | Compare connector output with independent reads and save restricted fixture output. Verify workflow discovery, an existing run at a known status, and Port assessment rows published from a live report. [Runnable Oracle](../../examples/port-federation/oracle.py) |
| Protect compatibility over time | Run both fixture portals, the Port connector and surface suites, and two-account HTTP acceptance in GitHub Actions. A change to the Port package, connector, surface, or Oracle must select acceptance. [CI](../../.github/workflows/ci.yml) · [Job selection tests](../../scripts/test_ci_changes.py) |

## Security boundaries exercised

| Boundary | Defensive check |
| --- | --- |
| Public access to exchange | Require JSON and cap request size and drain time. Return generic errors and apply `no-store` to responses. |
| Surface identity and catalog access | Reject mismatched client credentials, expired or invalid tokens, and use of a surface token at another mount or at core API routes. Check that a machine client cannot read a hidden entity, property, or relation or invoke a catalog write. |
| Upstream transport | Require HTTPS outside loopback, decline redirects, and keep authentication and invocation data out of diagnostics. |
| Delegated effects | Exercise mismatched installation, modified preview inputs, changed definitions, two workers with one journal, and a failed response after a reserved submission. Verify that workflow discovery remains available when submission is blocked, a changed expected version blocks before reservation, and redelivery reconciles a different returned version without a second submission. |
| Assessment publication | Require the intended destination blueprint schema, drop raw evidence from published rows, and refuse to apply fixture reports or reports with skipped connectors. |

The automated security evidence comes from local stand-ins, code review, and CI. It exercises declared trust boundaries with synthetic identities and data. Production depends on the site's Seikika access policy, Port machine permissions, a protected persistent journal, and secret management. Verify those settings on the disposable account before extending access. The remaining SaaS verification includes upstream approval policy, a live action result, and how the published assessment entities appear in Port. [Deployment and Oracle procedure](../../examples/port-federation/README.md#capture-a-live-oracle)

## Sources

- The contract and fixture design cite the Port OpenAPI and the relevant Ocean and Terraform source revisions. [Design sources](port-compatibility.md#sources)
- The research log records the test environment and the observed run and publication behavior. [Reproducible checks](../research-log/2026-12-08-port-catalog-delegation-and-independent-assessments.md)
