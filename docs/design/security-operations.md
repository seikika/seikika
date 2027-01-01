# Security monitoring and product security

*Status:* Implemented for the Seikika maintainer SDLC. See [the decision](../decisions/D01M8ME6KNJ12T21AXRPYK2Z2XH.md).

## Delivery

The `delivery` track carries workflow and supply-chain standards. The CI ratchet
runs pinned tools against the checkout. It covers `.github/workflows/`, internal
composite actions under `.github/actions/`, and distributed actions under `actions/`.
The workflow security campaign uses those offline results.

[Security monitoring](../../.github/workflows/security-monitoring.yml) runs weekly
on `main` and supports manual runs. OSV-Scanner checks the root Cargo lockfile and
tracked npm and pnpm lockfiles outside archived experiments. The same job
checks Cargo.lock against the pinned RustSec export. Authenticated zizmor
checks the same workflow and action directories for known-vulnerable action
references. Each job fails when the tool fails or reports an in-scope finding.
The jobs use current advisories, so their findings can change between commits.

The maintainer group owns triage. Review failed monitoring runs and alert queues
each week. In the first weekly review of each month, check the RustSec pin in
[`ci-tools.sh`](../../scripts/ci-tools.sh) and open a change for a newer snapshot
when available. Rerun the pinned Cargo scan and review each suppression in
[`osv-scanner.toml`](../../osv-scanner.toml) in that change. Fix the dependency
or document why the advisory does not apply and what ends the exception.

Repository admins verify secret scanning and push protection in GitHub's
security settings and review any bypasses. For a change to the generated release
workflow or its cargo-dist configuration, CI flags [`waivers.yaml`](../../.seikika/waivers.yaml)
for review. Compare the new zizmor findings with the cited decision, remove
resolved waivers and document any remaining exception.

## Product security

The maintainer group owns the `product-security` track. Its campaign requires
executable CI coverage and a current review for each
[product security contract](../../.seikika/testing/contracts.yaml).

| Contract | Acceptance criteria |
|---|---|
| Listener and authentication defaults | A bare CLI serve binds loopback. A container using `PORT` can bind all interfaces and defaults to token authentication. Development authentication off loopback requires explicit acknowledgement. Protected REST and MCP requests without credentials are refused. |
| Connector credential isolation | On supported Linux hosts, an in-image connector starts in its own Landlock domain and cannot inspect sibling credentials. The server keeps the approval signing key and the datastore password in memory. If Landlock is unavailable, `required` mode refuses the connector and `best-effort` mode reports its unconfined state. Secrets stay in memory: `seikika serve` reads none from a file and stops if `SEIKIKA_SECRETS_DIR` is set (D01M8VTR44WHRZXHKDKCWYZ7JP0). |
| Shared publication | Contending writers preserve read-your-writes. A failed tuple publication keeps the prior coherent revision or temporarily refuses access. Replicas recover without another input write. |
| Action admission | Commit the confirmation and initial run together. One worker owns dispatch. A second replica may observe the run and may recover it after owner loss. |

CI runs the CLI and API tests in [ci.yml](../../.github/workflows/ci.yml).
The authorization and confinement tests require OpenFGA and Landlock. The
[CLI smoke test](../../scripts/security-smoke.py) uses libseccomp to simulate
unavailable Landlock and checks the resulting refusals and readiness reports.
The historical Backstage comparison retains its
pinned evidence. Current campaign progress comes from the contracts and their reviews.

### Release security evidence

The maintainer group owns the `release-security` scorecard. It covers the
product security contracts in `.seikika/testing/contracts.yaml`. A control
is **covered** when its linked implementation and tests exist and CI discovers
its checks. **Reviewed** also requires a current testing-contract review with
no failed, uncertain or uncited criteria. The release campaign targets
reviewed for every control. The existing CI coverage ratchet still applies.

For release sign-off, inspect the assertions and the matching CI run. A test
path alone cannot establish a behavioral guarantee. Compare live OSV and the
pinned RustSec results, triage credential scanner matches privately, and
record deployment-only evidence for TLS, identity-provider configuration,
private volumes and edge caching in the operator's release record.

Run Security monitoring on the candidate revision. Attach the job summary
to the release record. Check the commit, scan time, scanner version, database
digest, lockfile digests and both outcomes. The pinned database covers
Cargo only. The live service exposes a point-in-time result and may change
between runs. If a scan fails, hold the release. Record each advisory ID,
affected package, owner, decision and remediation link. Rerun on the
corrected revision and retain both summaries. Changing an input during
the comparison invalidates it.

| Review area | Maintainer work |
|---|---|
| Shipped parser and tooling dependencies | [Rust](https://github.com/seikika/seikika/issues/599) and [npm](https://github.com/seikika/seikika/issues/600) |
| Provider identity and provisioning | [Portal](https://github.com/seikika/seikika/issues/601) and [SCIM and deployment](https://github.com/seikika/seikika/issues/609) |
| Field visibility, diagnostics and service transport | [Role matrix](https://github.com/seikika/seikika/issues/602), [service identity](https://github.com/seikika/seikika/issues/603) and [telemetry](https://github.com/seikika/seikika/issues/606) |
| Resource budgets and local credentials | [Worker and package limits](https://github.com/seikika/seikika/issues/604) and [harness lifecycle](https://github.com/seikika/seikika/issues/605) |

### Shared portal review

Use the following prompt when independently reviewing a change to shared
catalog permissions or action execution. Record the result against each
affected TestingContract using its `testing-contract-quality` assessment
brief. The product-security campaign tracks CI coverage and review freshness.

> Identify the trusted source of identity and every permission decision that
> admits a read, write, preview or dispatch. Follow one request across two
> replicas. Where can its policy, caller, or input revision change? For a
> storage failure, duplicate submission, concurrent approval and worker loss,
> compare the HTTP result with the durable rows and observed external effects.
> Name the test and assertion supporting each conclusion. Record any untested
> deployment assumption as unsure. For a finding, record the failing assertion,
> fix, rerun and independent disposition. Add a regression case when a review
> discovers a missing boundary.

Budget up to twice `SEIKIKA_POSTGRES_MAX_CONNECTIONS` per serving process for the
Seikika store, and 2 more. Ordinary database queries and lease sessions each have that cap.
The 2 answer reads while changes that wait hold all of the ordinary ones.
OpenFGA opens up to 10 of its own, or `OPENFGA_DATASTORE_MAX_OPEN_CONNS`. Exhausted lease capacity temporarily
refuses new work.

Use PostgreSQL for multiple serving replicas, including portals that run
connectors ([connector-control.md](./connector-control.md) §9). File-backed actions require one
serving host, durable local storage and filesystem support for file locks,
atomic rename and directory fsync. Keep the state directory across restarts.
Drain older servers before upgrading, including any active action workers.
A stopped worker can leave an external operation in flight. Recovery keeps
its audit record and never automatically repeats an ambiguous dispatch.

The PostgreSQL acceptance jobs exercise a real database, contending writers
and two serving processes. Inspect the external system before choosing whether to start a replacement run.

## Sources

- [zizmor audit rules](https://docs.zizmor.sh/audits/#known-vulnerable-actions)
- [OSV-Scanner source scanning](https://google.github.io/osv-scanner/usage/scan-source/)
- [GitHub security and analysis settings](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-security-and-analysis-settings-for-your-repository)
- [Listener authentication decision](../decisions/D01M885TA0R4HCZTVDSG9F0PHDQ.md) and [connector confinement decision](../decisions/D01M88668MR8K559A1NYSNQQTX0.md)
