# Inventory validation and retirement decision

**Keep Cartography for unverified workloads.** Reconcile every intended
scope against an independent source before retiring an existing collection job.

[Aggregate observations](internal-results.json) · [Module inventory](readiness.json) ·
[Operational runbook](../../integrations/cloud/OPERATIONS.md) ·
[Earlier performance and deletion tests](NOTES.md)

## Scope and decision criteria

The baseline is the ordered TOP_LEVEL_MODULES registry in
[Cartography 0.145.0](https://pypi.org/project/cartography/0.145.0/).
The [inventory builder](readiness.py) considers every stage on the same signals.
It counts distinct literal label declarations under the same-name model directory,
looks for a matching package and Rust connector, and identifies available
inventory evidence. A label count is a navigation aid. It misses generated or
shared labels, and an equal count does not prove equal semantics.

The benchmark registry pins the [source commit for tag 0.145.0](https://github.com/cartography-cncf/cartography/commit/3a2d79a4e3811b871cf3619c38da08c7c9a04b9a).
The measurements ran the published wheel. The source pin documents the
release reference and does not attest a byte-for-byte rebuild. These studies
remain exploratory under the repository's benchmark protocol.

The registry has 70 input stages plus index creation, ontology and analysis.
The original inventory found partial evidence for eight inputs. The
[follow-up replay](#offline-coverage-of-the-other-62-inputs) exercises
selected identities for the other 62. GitHub and GitLab already have Rust connectors,
but those alone do not establish Cartography query coverage. No stage is
certified for complete replacement. There is no general Cypher compatibility
layer. A production migration would require a list of the queries actually
in use and matching identities, edge directions, rule semantics, refresh
behavior and failure handling for each.

Cloudflare came first because the owner authorized a real read. AWS followed
because a local emulator can safely remove and restore grants. Kubernetes had
an existing disposable control plane. Azure and Google Cloud offered SDK page
readers. Syft and Trivy could inspect the actual Rust lockfile locally. AIBOM
had a testable graph shape with no need for private application metadata.
The earlier comparison remains specific to its [registered tasks](proposals.json).

## Offline coverage of the other 62 inputs

The [case register](providers.json) selects one identity projection for
each input left unverified in the original inventory. It pins the upstream
fixture bytes and the sorted identity digest. The related integration test
helps readers locate context. The [package profiles](../../integrations/cloud/packages/cloud-catalog/profiles.json)
define the field names, types and categories that a producer must emit.
The register stays with the experiment so the package has no Cartography
dependency. The [replay](provider_cases.py) requires the two rosters to match
the original 62 gaps.

| Check | Local result | Limit |
| --- | --- | --- |
| Simulated pages | 248 resources across 124 scopes. All 62 profiles used two accounts with overlapping IDs. | The test supplies the page boundaries. |
| Upstream fixtures | 122 resources across 62 scopes matched the registered IDs and expected ownership decisions. | Selected identifiers only. Some fixtures supply constants, dictionary keys or constructed objects. Zizmor counts unique rule names. |
| Cartography transforms | Native ID lists matched for Airbyte, Bitbucket, CircleCI, DigitalOcean, GitLab and Supabase. | The other 56 have fixture checks only. No live API, Neo4j load or full query comparison here. |
| Cloudflare replay | Two DNS records, three buckets, six deployed rulesets and eight rules. | A local response simulator combines upstream data with synthetic account and zone context. These features remain outside the live soak. |
| Upstream controls | 162 tests passed in nine upstream files with network access blocked. | These test Cartography itself. They do not add to Seikika's test count. |

The Bitbucket transform strips braces from project UUIDs. The adapter
normalizes that pair and rejects a collision. Duo's example leaves
`device_id` blank, so the endpoint profile uses `epkey`. The Cloudflare
control checks the same bucket name in separate jurisdictions, distinct
account and zone execution targets and a disabled deployment. Treat an
unmatched ID, lost page or scope change as incomplete evidence.

### Try a replay

Use the CLI and connectors from this checkout on PATH. The first two
commands run without credentials, network access or a Cartography install.

```sh
python3 -B experiments/cartography/provider_cases.py
python3 -B -m unittest discover -s experiments/cartography -p test_provider_cases.py
```

For the upstream pass, point `UPSTREAM` at a local Cartography source tree
at the pinned commit above. The harness reads selected literals without
importing the fixture modules. It rejects changed file hashes. The last
command also needs the Cartography 0.145.0 wheel and its provider dependencies.

```sh
python3 -B experiments/cartography/provider_cases.py --upstream "$UPSTREAM"
python3 -B experiments/cartography/provider_cases.py --upstream "$UPSTREAM" --transforms
```

To repeat the controls, use an isolated environment without credentials or
network access. In the source tree run the following Bash command with
pytest 8.4.2 and pytest-mock 3.15.1. Both are MIT licensed. The first run
omitted the mock plugin and seven Jira tests could not start. The rerun
loaded it explicitly. Python 3.12 emitted Cartography's compatibility
warning. Use Python 3.13 for its supported test runtime.

```bash
PYTEST_DISABLE_PLUGIN_AUTOLOAD=1 python -B -m pytest -q -c /dev/null \
  --noconftest -p no:cacheprovider -p pytest_mock.plugin \
  tests/unit/cartography/intel/{bitbucket/test_projects,digitalocean/test_pagination,jira/test_access,slack/test_channels,supabase/test_projects,zoom/test_users,cloudflare/test_access,cloudflare/test_cloudflare,cloudflare/test_dnsrecords}.py
```

### Supply projected pages

Use the optional [catalog adapter](../../integrations/cloud/packages/cloud-catalog/collect.py)
with the shared inventory package. A trusted producer strips unrelated
fields and supplies a source, account, explicit total and ordered cursors.
For example, this page belongs to scope `slack.east`.

```json
{"source":"slack","account":"east","cursor":null,"next":null,"items":[{"id":"C1"}],"total":1}
```

Call `pages("slack", "east", responses)` to check the stream before building a
snapshot. Use the output as the value of `scopes["slack.east"]` under
provider `catalog`. Keep the scope plan, required IDs and minimum counts
independent of the response. The experiment sets its own expectations from
known fixtures. Replaying an export cannot prove that a source listed every
resource or that its asserted tenant is authentic. The adapter has no live
capture mode. It maps scope membership and ownership, and leaves location
unspecified. Effective access, richer relationships, deletion semantics
and credentialed collection still require provider-specific work.

## Read-only Cloudflare reconciliation

The [SDK comparison](cloudflare_live.py) requires exactly one visible account.
Compare complete identities over two refreshes separated by a database reopen.
Record counts, missing permissions and differences privately. A denied read
is unknown. Omit a feature only when explicitly outside the accepted scope.
Verify role IDs separately from IAM permission groups. Neither catalog implies
effective access. Reconcile owner assignments independently of inventory counts.

## Company policy and change control

The example standard requires Worker observability. A locally generated plan with telemetry disabled failed. Enabling it
passed. Leaving it unknown until apply returned review required. The
[branch reader](../../integrations/cloud/cloudflare_gate.py) loads the exact
scorecard from the [package](../../integrations/cloud/packages/cloud-cloudflare/fragments/connector.yaml).
The [Terraform exercise](worker_plan.py) uses an inert token, fresh local state
and no apply. This checks the rule and gate output. A required protected CI
check and an agent authoring study remain untested.

The original [Kubernetes repair and branch regression](live-results.json)
and [PostgreSQL removal, restart and restore](persistence-results.json)
also reproduced byte for byte after the gate refactor.

## Other environments and failure cases

| Source | Check | Evidence boundary |
| --- | --- | --- |
| AWS | [Moto](simulators.py) created a bucket, EC2 instance, network context, IAM profile, role and managed policy. A detach was held, approved, then restored | Boto3 calls inside a network-blocked mock. No AWS CLI login or live account |
| Azure and GCP | [Official SDK readers](storage_sdks.py) each consumed two synthetic pages. Four resource IDs matched. Both denied second pages raised errors | HTTP responses simulated in process. Real CLI pagination, quotas and permissions remain open |
| Syft and Trivy | [Local scan](software.py) matched 543 package URLs and 1,716 direct dependency pairs per tool against Cargo.lock. Seikika scored 1,086 scoped components | Exact edge comparison uses the normalized inputs. Derived checks reconcile per-node counts and traversal availability. No vulnerability or fix comparison |
| AIBOM | [Single-source fixture](test_software.py) preserved model and tool references. Losing a link with unchanged component IDs held the refresh | Explicit instance IDs only. No live AI system or image joins |

Eight package versions in Cargo.lock contained a plus sign. The first lockfile comparison
incorrectly used literal plus signs in package URLs. Escaping them as %2B
fixed eight identities and 23 incident edges per scanner. Each result then
matched the complete lockfile graph. The Azure test double initially lacked
a raw response stream. Providing it let the real SDK pipeline run. The
Cloudflare SDK initially lacked the host proxy and trust settings. The final
run used the system trust store and explicit API origin with redirects disabled.

All 63 nonempty combinations of the six source packages ran in fresh portals.
The [durability tests](test_refresh.py) cover concurrent writers, unsafe
directories, interrupted collection, stale and out-of-order snapshots, an
aborted database transaction, failed last provider, recovery, changed approval
scope and private report export. This SQLite publisher is a single-host
workflow. It provides no distributed consensus, failover or automatic backup.
Held removals require a fresh read and explicit review. Test backup restoration,
sustained refresh latency, resource limits, authorization isolation and service
alerts in the intended deployment before cutover.

## Release checks

The [latest replay](verification-current.json) uses the same nine workloads
and two resident sizes as the [earlier run](verification.json). Keep these
receipts separate. The current run shared a host with compilation and test
jobs. Use it to check exact results. The timing tables in the original notes
describe their linked runs only.

The offline CI job runs the original security catalog exercises and the
inventory suite. It regenerates all nine S3 datasets and compares the current
CLI outputs with stored Cartography digests and the independent fixture oracle.
A new measurement of both implementations requires an exclusive, empty local
Neo4j instance. Follow the [replay instructions](NOTES.md#reproduce) and
save a new receipt. Review any source drift before replacing the current one.
Rebuild the release example whenever the engine changes. The source check
intentionally covers Cargo.lock, so a dependency update requires another run
to claim current parity.

The expanded operator checks cover backup replay into empty state, held
removals, failed attempt retention, historical graph queries, explicit
cross-provider links and split deployments. The SDK and OpenAPI package
examples run in new portals. The Worker scorecard now also runs against
explicit Wrangler targets. No cloud token is needed for CI.

## Verification and remaining release work

The initial run passed 52 inventory and lifecycle tests, 13 Python SDK tests
and 17 Rust connector tests across Cloudflare, GitHub and GitLab. Each of the
six adapter packages passed the CLI protocol checks. The recorded 27 paired
loads and ten resident snapshots passed offline verification. That check reads
the earlier measurements and hashes for their original five packages. It does
not measure the new adapters against a running Cartography instance.

Formatting checks covered Python and the affected YAML. The original 110 local links
under the inventory and comparison directories resolved. The writing profile
matched no files there. The example systemd user service and timer passed
systemd-analyze verify using a private runtime directory. The host could not
verify system units with its read-only runtime directory. The examples now
use a dedicated service account's user manager. Test credential provisioning,
user-manager availability after reboot and alert delivery on the deployment host.
The complete repository CI and coverage campaign were outside this run.

| Decision still open | Evidence needed to close it |
| --- | --- |
| Live Cloudflare coverage | Reconcile all selected products, jurisdictions and zones independently. Require observed nonempty examples for each relationship being retired |
| Ownership | Team-approved account and resource map, reconciled exceptions and a documented retirement owner |
| Query compatibility | Compare the organization's saved queries and downstream consumers against expected identity sets including negative cases. Preserve every unexplained mismatch |
| Durable operation | Restore from backup onto a clean host, test bulk deletions, measure sustained load and validate data access controls with real roles |
| Change prevention | Execute failing, repaired and indeterminate merge candidates in the protected CI environment. Require the exact reviewed revision |
| Provider breadth | For each unverified input stage, implement equivalent collection, relationships, gaps and cleanup or document that it is outside a separately scoped migration |

## Reproduce

Build the [matching tools](../../integrations/cloud/README.md#replay-locally).
Run commands from the checkout root. Use isolated Python environments. The
core regression suite uses Python 3.11+ and PyYAML. No account is required.

```sh
python3 -B -m unittest discover -s experiments/cartography -v
python3 -B experiments/cartography/readiness.py
python3 -B experiments/cartography/recheck.py
python3 -B integrations/cloud/examples/verify.py
```

For inventory regeneration install Cartography 0.145.0 in the comparison
environment. Verification reads the wheel's registry and model source. It
does not start Cartography or connect to Neo4j.

```sh
python3 -B experiments/cartography/readiness.py --verify
```

Run the SDK cases in separate environments with the versions below. Keep the
account token out of all jobs except the last command. For Terraform, use
1.10.5 with Cloudflare provider 5.10.1 available through init or a reviewed
filesystem mirror. For the scanner exercise put Syft 1.27.1 and Trivy 0.77.0
on PATH. These cases create temporary files and require no customer data.

```sh
python3 -B experiments/cartography/simulators.py
python3 -B experiments/cartography/storage_sdks.py
python3 -B experiments/cartography/software.py
python3 -B experiments/cartography/worker_plan.py
```

For a read-only run, build the Rust Cloudflare connector and add target/debug to PATH.
Use a private host, the approved single-account token and trusted
executables. The command prints only aggregate observations.

```sh
cargo build --locked -p seikika-connector-cloudflare
python3 -B experiments/cartography/cloudflare_live.py
```

## Third-party use and provenance

The review covered local use of published tools and libraries, original
fixtures and public API shapes. No upstream test suite, customer export,
provider implementation or binary is redistributed. Local scanner inputs
are this checkout's lockfile. Live access was limited to authorized read calls.
The tools below were used for functional validation. The earlier comparative
timings have different storage costs and cannot predict a production speedup.

| Tool or library | Version and source | Use and license |
| --- | --- | --- |
| Cartography | [0.145.0](https://pypi.org/project/cartography/0.145.0/) | Inspect the registry, replay pinned [test data](https://github.com/cartography-cncf/cartography/tree/3a2d79a4e3811b871cf3619c38da08c7c9a04b9a/tests/data) locally and run selected tests and transforms, Apache-2.0. No upstream files are vendored. |
| Cloudflare SDK and provider | [Python 5.11.0](https://pypi.org/project/cloudflare/5.11.0/) and [Terraform 5.10.1](https://registry.terraform.io/providers/cloudflare/cloudflare/5.10.1) | Owner-authorized SDK GETs and local planning with a verified provider archive, Apache-2.0 |
| Moto and Boto3 | [5.1.17](https://pypi.org/project/moto/5.1.17/) and [1.40.61](https://pypi.org/project/boto3/1.40.61/) | In-process AWS simulation, Apache-2.0 |
| Storage SDKs | [Azure 25.3.0](https://pypi.org/project/azure-mgmt-storage/25.3.0/) and [Google 3.18.2](https://pypi.org/project/google-cloud-storage/3.18.2/) | Local SDK paging on original examples, MIT and Apache-2.0 respectively |
| Syft and Trivy | [1.27.1](https://github.com/anchore/syft/releases/tag/v1.27.1) and [0.77.0](https://github.com/aquasecurity/trivy/releases/tag/v0.77.0) | Native package reports, Apache-2.0. Archives checked against release checksums or release asset digests |
| Terraform CLI | [1.10.5](https://releases.hashicorp.com/terraform/1.10.5/) | Local plan generation under the Business Source License, no hosted Terraform offering or redistribution |
