# GitHub fleet results

Score every repository in an organization on a tool that needs a checkout, without changing any
repository. A central repository's workflows check out each target, run the tool and write one
result file per repository to a results branch. This portal reads that branch and scores each
result against the organization's inventory.

**Status: proposal.** The portal side runs today on fixtures. The two GitHub Agentic Workflows
files in [`workflows/`](workflows/) are sketches: their frontmatter validates against gh-aw's
workflow schema, but they have not been compiled or run on GitHub. The design, its limits and the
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

- [`seikika-fleet-orchestrator.md`](workflows/seikika-fleet-orchestrator.md) runs daily. Its steps
  ask this portal which repositories have no current, completed result, then the agent dispatches
  a worker for each, at most 20.
- [`seikika-fleet-worker.md`](workflows/seikika-fleet-worker.md) checks out one target with a
  GitHub App token, runs zizmor in deterministic steps, writes `<repo>/zizmor.json` and
  `<repo>/zizmor.sarif` to the results branch through `repo-memory`, and ends with a `noop` so no
  model runs.

The worker's scan step was run locally on the Seikika repository with zizmor 1.32.0, and its
output validated against the schema and scored. The research log records the run.
