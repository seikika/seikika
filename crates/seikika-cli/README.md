# seikika-cli

This package builds the `seikika` binary. Use the command line to check standards
in a repository, serve a portal, or work with its catalog and actions.

## Get started

Follow [Install Seikika](https://seikika.com/start/install/) to choose a release
or build from source. Run `seikika --version` to confirm the binary is available
and see the installed version.

- [Score a practice repository](https://seikika.com/start/quickstart/)
- [Explore a local portal](https://seikika.com/start/portal/)
- [CLI reference](https://seikika.com/start/cli/)

## Query a checkout and live tools

From the repository root, put the built CLI on your path and run this example.
It uses the reference portal's fixtures. Payments should have one passing
GitHub App check and zero HTTP reads.

```sh
export PATH="$PWD/target/debug:$PATH"
seikika sql --tables
seikika sql --portal examples/reference-portal "
  SELECT s.id, s.owner, a.outcome
  FROM catalog.services s
  JOIN standards.assessments a ON a.subject = s.id
  WHERE a.standard = 'github-app-hygiene' AND s.id = 'repository:payments-api'"
```

Use `--explain` to see the tables and SQLite plan before opening a source.
The CLI accepts a single read query with a limited set of functions.
Use distinct column names and an explicit `ORDER BY` for repeatable results.
Fields, provenance and other nested values are JSON text. For example,
`fields->>'tier'` reads the tier. The existing `seikika query` still accepts CEL.

### Check a standard and replay the evidence

This command checks whether Git tracks the workspace manifest. It saves the
input file list and the query to a new file in a temporary directory.
Replay checks the result digest offline. The last command asks a new question
of the same file list.
Use `evidence.results` to inspect the saved result rows and
`evidence.observations` to inspect individual GitHub and Argo CD reads.

```sh
evidence=$(mktemp -d)/tracked.json
seikika sql --workspace . --standard tracked --capture "$evidence" \
  "SELECT path AS subject, path='Cargo.toml' AS passed
   FROM workspace.files WHERE path='Cargo.toml'"
seikika sql --replay "$evidence"
seikika sql --from "$evidence" 'SELECT count(*) AS files FROM workspace.files'
```

Each standard returns one row per subject. Use 1 for pass, 0 for fail and
NULL for unknown. Return every applicable subject, including those with
missing evidence. A failed lookup makes every verdict in that query unknown.
Exit code 1 means a failed or unknown check, an empty standard population or
an incomplete live read. Exit code 2 indicates an invalid request or a source
or execution error. Check the JSON `rows`, `incomplete` and `observations`.
A missing capture input stops offline evaluation.

**Keep captures private.** A capture includes whole input relations, even
rows omitted by the final filter. Its checksum detects accidental changes.
Only replay files from a trusted source. Times are Unix seconds. Each
provider observes its own state during the run. Cached observations can
predate the start time.

### Choose the sources

- `--portal PATH` reads fixtures and derives catalog rows and scorecards.
  Add `--live` only for trusted portals. It runs the portal's configured
  connectors with the same local authority as a report. The HTTP budget
  covers direct lookups and child requests only.
- `--workspace PATH` lists tracked paths in a Git checkout.
- `--github OWNER/REPO` adds a repository. Repeat it or use
  `--github-org OWNER` to map local `repository:slug` IDs to that owner.
  Direct reads use `GITHUB_TOKEN` at api.github.com. Branch protection
  covers classic review settings. A 404 leaves the evidence unknown.
- `--argocd APP` looks up an application using `ARGOCD_URL` and optionally
  `ARGOCD_TOKEN`. Direct lookups share observations within each query.
  Supply `--cache PRIVATE_DIR --ttl 60` to reuse successful direct reads
  for up to a minute. Use a trusted directory and omit the cache when
  permissions change or a check requires fresh evidence.
- `--child east=URL` queries a served portal as the holder of
  `SEIKIKA_SQL_EAST_TOKEN`. Only configure trusted endpoints. Repeat with
  a different alias to join portals. Use HTTPS or loopback HTTP.
  For local development, `--dev-user ann` works on numeric loopback addresses.
  Use `--kind` and `--filter` for child entity lists, `--scorecard` for
  assessments and level totals, and `--panel ENTITY=NAME` for panel rows.
  A failed page or a change of snapshot during pagination stops the query.

For example, replace `YOUR_ORG` with the GitHub organization that owns
the repositories in your portal. Inspect the plan first. Remove `--explain`
to read review settings. Choose a budget that covers two reads per repository.

```sh
seikika sql --explain --portal examples/reference-portal --github-org YOUR_ORG \
  --budget 10 --standard reviews "
  SELECT s.id AS subject, b.required_approvals >= 1 AS passed
  FROM catalog.services s
  LEFT JOIN github.branch_protection b ON b.full_name = s.repository
  WHERE s.owner = 'group:payments' ORDER BY subject"
```

To preview a repair, select exactly one entity ID as `subject` and pass
`--preview-action NAME --inputs '{}'`. For a child portal, also select
its alias as `portal`. Review the preview and its blockers. Use the existing
`seikika run` commands for confirmation, approvals and verification.
