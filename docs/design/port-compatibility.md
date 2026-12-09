# Compatibility with Port catalog and action APIs

*Status: Built with fixture and stand-in verification. Live Port verification awaits a disposable account.*

Seikika federates Port installations through one connector entry per installation. It can project the resulting catalog through the Port and Backstage surfaces, and independently evaluate the catalog, its model, its self-service actions, and its native scorecards. Decision D01M9BJCEK6DV4DZ4KMDJEB8CHT. This design covers the operators and users of the box. The connector, Port surface, and assessment package are tools in the box. [Two-installation example](../../examples/port-federation/README.md)

## Catalog ingestion and identity

| Port API | Use |
| --- | --- |
| `POST /v1/auth/access_token` | Exchange machine credentials for a cached bearer token. Retry a read once after 401. |
| `GET /v1/blueprints` | Establish the visible model and optional operator allowlist. |
| `POST /v1/blueprints/{blueprint}/entities/search` | Read bounded pages using response `next` as the next request's `from`. |
| `GET /v1/blueprints/{blueprint}/entities/{identifier}` | Refresh one entity by its exact identifier. A Port JSON 404 counts as missing. |
| `GET /v1/blueprints/{blueprint}/scorecards` | Read definitions as evidence for independent assessments. |
| `GET /v1/actions?version=v2&trigger_type=self-service` | Read legacy action summaries. |
| `GET /v1/workflows?isDeleted=false` | Optionally read modern workflow summaries. |

A transient read failure, malformed page, repeated cursor, unexpected blueprint, or duplicate ID blocks completion of the snapshot. Each installation keeps its own readiness and freshness. Entity IDs combine the installation, original blueprint, and a reversible encoding of the entity identifier. Relations resolve against the same source installation. The Port surface prefixes imported blueprints with the installation name. The example explicitly maps Port services to Backstage Components so other Seikika catalogs can share the same native kind.

## Delegation and delivery

Seikika previews and confirms each configured action. It binds the remote route, input digest, operation, target, and definition or version to the preview. An entity-bound action requires matching installation and blueprint. Execution uses the Port machine identity. Port handles invocation and approval, and Seikika tracks the upstream run. Modern workflows use `/v1/workflows/{identifier}/runs` and legacy actions use `/v1/actions/{identifier}/runs`. The connector refreshes the corresponding run endpoint until terminal.

Port does not document an idempotency key for either submission endpoint. A durable journal stores an exclusive reservation before sending and records the returned Port run ID. On a lost response, a second delivery fails closed. The operator inspects Port before deciding whether to create another Seikika run. See the [journal deployment contract](../../crates/seikika-connector-port/README.md).

The modern workflow trigger accepts inputs and a trigger node. The version parameter is available only on reads. Workflow submission defaults to blocked under D01M9DH935AVF85AC7F0C3EYZB1. A low-risk binding may opt in with `unversionedTrigger.expectedVersion`, which Seikika checks at preview and before submission. The remaining edit window is managed in Port. A different returned version produces a failure with the Port run ID and retains the receipt for redelivery.

## Compatibility surface and score publication

The Port surface reads Seikika's versioned API as each caller. Its scope is the catalog read contract. Opt-in machine credentials exchange produces a short-lived mount-bound signed JWT. Core holds the signing key and mints the usual per-request read delegation for the surface process. A caller can use the same credentials against any replica of that configured portal. [Surface endpoints and authentication](../../crates/seikika-surface-port/README.md)

Seikika's scorecards evaluate Port definitions and ownership evidence in a report. An optional publisher upserts the resulting levels and rule outcomes as ordinary entities in Port. Port operators can display these results in their own portal. Publication requires an operator-provisioned blueprint and separately scoped write credentials.

The ownership score accepts a single team identifier, an array, or the array inside a union source slice. One nonempty slice proves an assignment. An empty slice leaves the other sources unknown. A returned query is preserved under `portTeamSelector` and also scores as unknown. Raw team evidence remains in the source record.

## Sources

The [requirements and security verification checklist](port-verification.md) maps each capability to its local and CI evidence.

- Port OpenAPI for regional origins, entity pagination, action and workflow submission, and run query envelopes. [OpenAPI](https://docs.port.io/openapi.json)
- Ocean's token lifecycle, entity search, and run state enum corroborate the API contract. [Ocean e1f4bef](https://github.com/port-labs/ocean/tree/e1f4bef9f341344d5d84292748a982b40c6bce5d/port_ocean/clients/port)
- The public provider corroborates the legacy action and scorecard response wrappers. [Port Terraform provider 4bcd1e6](https://github.com/port-labs/terraform-provider-port-labs/tree/4bcd1e62acc7b60cdd39713e0a721ee123870181/internal/cli)
- The offline Rust tests and the replayable Oracle are linked from the example. The Port SaaS run is pending access to a disposable account. [Oracle](../../examples/port-federation/README.md#capture-a-live-oracle)
