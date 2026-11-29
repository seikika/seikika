# Security monitoring and product security

*Status:* Implemented for the Seikika maintainer SDLC. See [the decision](../decisions/D01M8ME6KNJ12T21AXRPYK2Z2XH.md).

## Delivery

The `delivery` track carries workflow and supply-chain standards. The CI ratchet
runs pinned tools against the checkout. It covers `.github/workflows/`, internal
composite actions under `.github/actions/`, and distributed actions under `actions/`.
The workflow security campaign uses those offline results.

[Security monitoring](../../.github/workflows/security-monitoring.yml) runs weekly
on `main` and supports manual runs. OSV-Scanner checks the root Cargo lockfile and
tracked npm and pnpm lockfiles outside archived experiments. Authenticated zizmor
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
| Connector credential isolation | On supported Linux hosts, an in-image connector starts in its own Landlock domain and cannot inspect sibling credentials. If Landlock is unavailable, `required` mode refuses the connector and `best-effort` mode reports its unconfined state. |

CI runs the CLI and API tests in [ci.yml](../../.github/workflows/ci.yml).
The authorization and confinement tests require OpenFGA and Landlock. The
[CLI smoke test](../../scripts/security-smoke.py) uses libseccomp to simulate
unavailable Landlock and checks the resulting refusals and readiness reports.
The historical Backstage comparison retains its
pinned evidence. Current campaign progress comes from the contracts and their reviews.

## Sources

- [zizmor audit rules](https://docs.zizmor.sh/audits/#known-vulnerable-actions)
- [OSV-Scanner source scanning](https://google.github.io/osv-scanner/usage/scan-source/)
- [GitHub security and analysis settings](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/enabling-features-for-your-repository/managing-security-and-analysis-settings-for-your-repository)
- [Listener authentication decision](../decisions/D01M885TA0R4HCZTVDSG9F0PHDQ.md) and [connector confinement decision](../decisions/D01M88668MR8K559A1NYSNQQTX0.md)
