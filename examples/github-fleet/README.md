# GitHub fleet results

Score every repository in an organization on a tool that needs a checkout, without changing any
repository. A central repository's workflows check out each target, run the tool and write one
result file per repository to a results branch. This portal reads that branch and scores each
result against the organization's inventory.

**Status: very early and experimental.** Don't build on this example yet: it waits until the
Seikika core and the actions framework are solid. The portal side runs today on fixtures. The workflows in
[`workflows/`](workflows/) are sketches that have not run on GitHub. The two GitHub Agentic
Workflows files validate against gh-aw's workflow schema, and the plain worker passes actionlint
and zizmor. The design, its limits and the
proposals are in [github-fleet.md](../../docs/design/github-fleet.md).

## Run the portal on its fixtures

From the Seikika checkout, after the
[maintainer build](../../docs/design/maintainer-sdlc.md#5-local-prerequisites):

```sh
cargo build -p seikika-cli -p seikika-connector-git-files
target/debug/seikika validate examples/github-fleet
target/debug/seikika test examples/github-fleet
```

`test` reports 6 passed. Each test is one case the scorecard must tell apart:

| Repository | Result on the branch | `fleet-zizmor` level |
|---|---|---|
| `acme/payments` | Current, completed, no findings | gold |
| `acme/storefront` | Current, one high-severity finding | bronze |
| `acme/search` | Completed, but for an older commit than the inventory's | bronze |
| `acme/ledger` | The worker failed; the error is kept as evidence | none |
| `acme/docs` | No result at all | none: `has-result` fails, so a gap in coverage can't raise a score |
| `acme/billing` | A file that names `acme/payments` | none for billing, and payments is unaffected |

## Read the results branch

[`results-branch/`](results-branch/) stands in for a checkout of the `memory/seikika-fleet` branch:
one directory per repository and one `zizmor.json` per directory. The `fleet` connector is
`builtin:git-files` in local mode, which reads `<root>/<repo>/zizmor.json` as one record per
repository. To see the records it gives, run this from this directory:

```sh
../../target/debug/seikika connector records --portal . --name fleet
```

It prints five records with external IDs such as `git:acme/payments/zizmor.json`, and the file's
JSON under `data.content`. [`fixtures/fleet.ndjson`](fixtures/fleet.ndjson) is that output, so the
tests replay exactly what the connector reads. The inventory in
[`fixtures/github-org.ndjson`](fixtures/github-org.ndjson) replaces a live `githubOrg` scan, which
needs a GitHub App or token for the `acme` organization.

## The result contract

[`fleet-result.schema.json`](fleet-result.schema.json) is the proposed `fleet-result/v1` contract: the
repository, the commit scanned, the tool and the command that reproduces its findings, the worker
run, and either a summary with a sibling SARIF file or an error. Validate a result with any JSON
Schema 2020-12 validator, for example:

```sh
python3 -c 'import json, jsonschema; jsonschema.validate(json.load(open("results-branch/ledger/zizmor.json")), json.load(open("fleet-result.schema.json")))'
```

No output means the file is valid.

## The workflows

- [`seikika-fleet-orchestrator.md`](workflows/seikika-fleet-orchestrator.md) (gh-aw) runs daily.
  Its steps ask this portal which repositories have no current, completed result, then the agent
  dispatches the scan worker for a random 20 of them.
- [`seikika-fleet-scan.yml`](workflows/seikika-fleet-scan.yml) (plain Actions) is the recommended
  worker. It mints a read token for its one target and a write token for the fleet repository,
  runs zizmor, and commits `<repo>/zizmor.json` and `<repo>/zizmor.sarif` to the results branch.
  Runs for different targets run in parallel.
- [`seikika-fleet-worker.md`](workflows/seikika-fleet-worker.md) (gh-aw) is the same worker for when
  a run also needs an agent. It writes through `repo-memory` and ends with a `noop` so no model
  starts. It overrides gh-aw's concurrency groups, which otherwise run one agent job per engine
  at a time.

Both workers' scan steps were run locally on the Seikika repository with zizmor 1.32.0. Their
output validated against the schema, and the portal scored it. The research log records the run.
