# Backend connector verification

For the registry distributions, run `mise run test:connector-sdks` after building the CLI, its in-image connectors and the JavaScript workspace. Install the Python dependencies from `examples/reference-portal/tools/requirements.txt` to validate output against the message schemas. The test builds a wheel from the sdist, packs the npm tarball, installs both into temporary projects, and runs the package examples against the current host. [Release-candidate results](../../docs/research-log/2026-12-10-connector-sdk-release-candidates-as-installed-packages.md)

The earlier release-candidate branch was `feature/backend-connector-wire-v1-hardening` on `main` at `89eb0a2fcd2ffe67151df43f2a062ebc8a1e497c` (PR #186). It includes the squash merge of [PR #183](https://github.com/seikika/seikika/pull/183) at `924743da4b422d2e435b2bcd3af6383eaaecf3cf`. The implementation and qualification tests are at `7bafff68035c9b1973d4ef8c82e8b48e7c965a9a`. The original branch and its earlier results were preserved at `b0525d0ea74361622775ae58c48c58ede9a77435` (base `bb56539c`). Both rounds ran on 2026-11-28 using Linux x86-64, Python 3.12.14, Node 24.22.3, TypeScript 5.9.3, Go 1.24.6 and Rust 1.97.0.

## Production qualification on the PR #186 base

| Check | Observed result |
| --- | --- |
| `python3 extensions/connectors/tests/lifecycle.py` | A silent startup, a worker that closed stdout, and an overdue refresh each triggered recovery. The interrupted commands reported failed or timed out and the replacement served a successful read. Invalid JSON, invalid schema and out-of-scope records left the existing entity intact. |
| Offline failure handling | Registration, response and process-exit stalls hit the configured one-second report deadline. The CLI reaped each worker. Incomplete snapshots, malformed JSON and an unsuccessful exit produced no report. A failed drive preserved a previous export byte for byte. |
| `python3 extensions/connectors/tests/postgres.py` | Python, Node and Go each served and refreshed the same dashboard on PostgreSQL 16.16. A fresh host with all connectors off retrieved the entity. Multi-batch scans yielded exactly 1,201 and then 1,131 IDs and titles, including removal of the 70 stale records. |
| `extensions/connectors/tests/with-grafana.sh` | Each SDK passed 27 shared vectors and 11/11 host conformance checks against both the HTTP fixture and the real provisioned Grafana. Each also passed the empty-inventory and missing-ID test, CLI drive, offline report, served entity, and scoped refresh. |
| Release and minimum-runtime compatibility | All three SDKs passed against the 0.2.1 CLI on the loopback fixture. The current CLI passed 11/11 with the released Rust git-files connector. Current-host loopback tests passed at Python 3.10.22, Node 22.18.0 and Go 1.21.13. |
| `scripts/m4-acceptance.sh` | GitHub 14/14 and git-files 11/11. GitHub, git-files and SCIM supplied the reference portal on PostgreSQL 16.16 and OpenFGA. All five reference files were byte-identical. Chromium observed a new snapshot after refresh. SCIM revocation took 0.91 s in this run. |
| `extensions/connectors/tests/with-gitlab.sh --federation` | Against disposable GitLab CE, both Rust and Python passed 12/12, agreed on two groups and one project, and passed scoped refreshes. All nine federated scenarios after setup passed with Python installed as the GitLab connector. |
| Existing service catalog | Native Grafana and Cloudflare each passed 11/11. The guest API, protected operations endpoint and browser assertions also passed with OpenFGA and Chromium. |
| Maintainer checks | Locked workspace build, rustfmt, Clippy, Ruff, module coupling and all 42 validation-parity checks passed. Workspace tests reported 410 passed, zero failed, zero marked ignored. The default Landlock test returns early on this kernel. The repository CI verdict passed with zero regressions and 122 unknown outcomes under the documented skip list. |
| Required confinement | The live required-mode host refused to launch the worker, `/readyz` reported one refusal, and the child never started. A restricted container also refused. The explicit positive gate exited 1 here. Run `lifecycle.py --require-landlock` on the target kernel before relying on successful confined execution. |

The host scope check uses the actual dispatched command. The PR #186 deletion-threshold tests dispatch their synthetic requests before submitting replies, as real connectors do. The tests retain the upstream assertions for 90% and 80% removal. These are single-host functional tests. The two inventory sizes exercise batching and reconciliation and do not establish a throughput or latency target for a production workload. [Operations and release commands](operations.md)

## Initial SDK qualification

| Connector | Shared SDK command vectors | Current CLI against real Grafana | Released 0.2.1 CLI against HTTP fixture |
| --- | ---: | --- | --- |
| Python dashboard reader | 27 passed | 11/11 kit checks, drive, report, serve and refresh passed | 10/10 kit checks, drive, report, serve and refresh passed |
| TypeScript on Node | 27 passed | 11/11 kit checks, drive, report, serve and refresh passed | 10/10 kit checks, drive, report, serve and refresh passed |
| Go dashboard reader | 27 passed | 11/11 kit checks, drive, report, serve and refresh passed | 10/10 kit checks, drive, report, serve and refresh passed |

The Docker check provisioned the repository's `seikika-runtime` dashboard in `grafana/otel-lgtm:0.41.2`. All three readers produced identical record data. The offline report contained `dashboard:seikika-runtime`, the served entity had title `Seikika runtime`, and the HTTP refresh returned a successful correlated command with one record and a snapshot. Each language also passed the current CLI/HTTP checks against a deterministic loopback fixture. [Dashboard fixture](../../examples/cloudflare-containers/observability/dashboard.json) · [Integration runner](tests/check.py)

Additional cases checked UTF-8/CRLF, invalid JSON and unknown messages, 8 MiB boundaries, a missing final LF, oversized record output, duplicate scopes, expired and invalid deadlines, missing dashboards, upstream HTTP 503, and both legacy command IDs. The multi-kind sources completed an empty scan, emitted a record for a second kind, failed during that scan, omitted its snapshot marker, and stayed available for the next command. Each test checked that the private callback diagnostic stayed out of stdout and stderr. A separate offline report retained an unsolicited record and discarded a record, delete and completion tagged for another command. The host returned HTTP 400 for malformed JSON and 422 for an unknown ingest message. [Named command vectors](tests/cases.json) · [Multi-kind source fixtures](tests/sources)

The loopback suite also passed with Python 3.10.22, Node 22.18.0 and Go 1.21.13. It exercised the same 27 command vectors and the report, serve and refresh checks on each. Fractional timestamps include one- and nine-digit fractions. Invalid civil dates and numeric offsets fail as typed command errors.

The first Python connector and raw Perl connector each passed 11/11 checks on the branch and 10/10 on the released host. Python wheel and npm tarball installs in clean local consumers each passed 11/11. A separate Go consumer built from the README with an offline module replacement and passed 11/11. The standalone Go dashboard executable also passed the new-language `--candidate` path.

The published v0.2.1 Linux CLI tarball had SHA-256 `954dfb0487fc2e9da5ec0668112cbd5ef1853f44c981c164c327f9db76270dfe`. Its older host launches connectors with the selector absent. Its conformance kit has ten checks. The branch adds a check for complete correlated refresh exchanges. In the other direction, the updated CLI passed 11/11 with the released v0.2.1 Rust `git-files` binary reading the reference portal's local catalog fixture. [Release assets](https://github.com/seikika/seikika/releases/tag/v0.2.1)

## GitLab CE replacement

The isolated GitLab CE 19.6.1 fixture seeded a private group with a developer, its private subgroup with a guest, and one project. The readers used the same local read-only token. The test compared every emitted field, including membership thresholds, parent paths and project IDs. It also compared present and missing lookups for each kind. [Parity assertions](tests/gitlab_parity.py) · [Fixture entry point](tests/with-gitlab.sh)

```text
Rust GitLab: gitlab: 12 passed, 0 failed; 2 groups, 1 project, both scoped refreshes passed
Python GitLab: gitlab: 12 passed, 0 failed; 2 groups, 1 project, both scoped refreshes passed
GitLab CE: every Python record ID, kind and data field matched the Rust connector
```

The repository's `scripts/gitlab-acceptance.sh` finished with `GitLab acceptance: all checks passed` using the Python reader in the GitLab connector slot. Its nine numbered scenarios after setup covered action discovery, ordinary and squash merge requests, a signed child pipeline and its artifact, input round trips, project restrictions, plain git, a direct pipeline action, group-based approval and token-bound identity. All requests, repositories and runner jobs used the disposable local GitLab. [Existing acceptance script](../../scripts/gitlab-acceptance.sh)

The four local GitLab unit tests also passed. They cover pagination past 100 records, encoded nested group paths, a missing page, the page limit, and filtering direct memberships.

## Reproduce

From the checkout root, build the normal embedded assets first on a fresh clone. Put the Go and Node toolchains on PATH. The default suite needs no source service credentials.

```sh
pnpm install --frozen-lockfile
pnpm build
cargo build --locked --workspace
python3 extensions/connectors/tests/check.py
python3 extensions/connectors/tests/native_scope.py
python3 extensions/connectors/tests/lifecycle.py
python3 extensions/connectors/tests/postgres.py
extensions/connectors/tests/with-grafana.sh
python3 extensions/connectors/tests/check.py --legacy-host --seikika /path/to/released/seikika
extensions/connectors/tests/with-gitlab.sh --federation
```

The regular SDK CI entry point is `check.py`. After building the native workspace and runner connectors, `native_scope.py` tests that a lookup for an ID belonging to another kind stays scoped to the request. A Docker-enabled job can run `with-grafana.sh` instead. The GitLab runner is separate because it provisions a complete CE instance and CI runner. Shared workflow wiring remains a follow-on for the integrating branch.

## Initial host compatibility and static checks

| Check | Observed result |
| --- | --- |
| `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| `SEIKIKA_OPENFGA_BIN=/path/to/openfga cargo test --workspace --locked` | 378 reported passed, 0 failed, 0 marked ignored. The default Landlock test returns early on this runner. |
| Required runtime checks | OpenFGA-required authz tests passed (15). The Landlock-required API run reported 13 passed and one failure because this kernel has no Landlock. The stdio supervisor tests ran in its default best-effort mode. |
| `scripts/m4-connectors-smoke.sh` | All five reference outputs byte-identical, including authorization tuples |
| `scripts/service-catalog-acceptance.sh` with OpenFGA, Chromium, Playwright | Existing native Grafana and Cloudflare connectors each passed 11/11. The API and browser assertions passed. |
| `seikika validate` on the new Grafana and reference portals | 0 errors across both, including 29 reference fixture messages |
| `python3 scripts/validate-parity.py` | 42 checks, 0 mismatches |
| Existing `seikika connector test` CI cases | Workspace 32/32, surfaces 13/13, CI-lint 12/12. Workspace and runner preserve the requested kind on records and misses, including NDJSON sources with a different ID prefix. |
| `pnpm check:coupling` | 23 modules, 40 internal edges, 0 findings |
| Repository CI scorecard | Passed against the committed baseline with zero regressions. The CI invocation skips `runner,github-actions`; 122 excused or non-gating rule outcomes were unknown. The only baseline addition is the gold-rated Node SDK package. |
| SDK type and formatting checks | Strict TypeScript NodeNext typecheck, Go build and vet, Ruff 0.14.0, Yamark 0.6.1, ShellCheck 0.11.0 and shfmt 3.12.0 passed. All 12 example frames in the wire guide validated against the existing JSON Schema. |

## Coverage limits

The language examples cover serial stdio pull connectors. They support full scans and refresh by external ID. The host can time out a caller while a synchronous source callback is still running. Bound upstream I/O in the callback. The SDKs check expiry at work and emission boundaries, and Go passes the deadline in the callback context. The current stdio host enforces the same 8 MiB frame ceiling as the three SDKs. Frame size is fixed for this implementation and the host performs no limit negotiation. [Wire contract](v1.md)

The cross-language Grafana example reads dashboard inventory. The repository's native Grafana integration also queries Prometheus metrics and has its own acceptance check. Remote connector transport and action executor SDKs are outside this stdio change. The tested platforms were Linux and the runtime versions listed above.
