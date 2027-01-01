# Check SQL standards with controlled inputs

These examples exercise `seikika sql --checks` in a source build. See the
[rollout procedure](../../docs/design/sql-readiness.md) before using live sources.

Build with `cargo build --locked -p seikika-cli --bin seikika` and put
`target/debug` first on PATH. Work from the repository root and use
Node 24 for the two fixture commands. Review each JSON definition before
running it. A source runs as your OS user. Use a dedicated account.

## Exercise production and supply chain checks

```sh
p=examples/sql-standards
work=$(mktemp -d)
seikika sql --portal examples/reference-portal --budget 0 \
  --source deployments="$p/deployments.json" --checks "$p/production.yaml" \
  --capture "$work/production.json" --metrics
seikika sql --replay "$work/production.json"
seikika sql --portal examples/reference-portal --budget 0 \
  --source artifacts="$p/artifacts.json" --checks "$p/supply-chain.yaml"
```

Run each line separately. All three commands should exit 1. Checkout Web
fails both branch protection and deployment health. Checkout Web and
Ledger fail the artifact rule. Payments passes all three rules. The
deployment and artifact responses are synthetic. Check subject names,
outcomes and exit codes before replacing the fixture commands. Use
`--explain` without `--capture` to inspect the proposed reads first.

## Join three installed clients

Use an isolated home with a working Steampipe installation and its local
database. Check the [versions and permissions](#tool-permissions) below.
The clients run fixed literal queries with no cloud account. Steampipe
may need to download its database on first use. Review credentials,
configuration and startup scripts reachable from HOME.

```sh
p=examples/sql-standards
export STEAMPIPE_INSTALL_DIR="$HOME/.steampipe"
export STEAMPIPE_UPDATE_CHECK=false STEAMPIPE_TELEMETRY=none
seikika sql --budget 0 --checks "$p/providers.yaml" \
  --source duckdb="$p/duckdb.json" --source stackql="$p/stackql.json" \
  --source steampipe="$p/steampipe.json"
```

Expect one pass for `fixture` and exit 0. DuckDB emits a JSON array,
StackQL returns its integer as text and Steampipe wraps rows in an
object. Recheck the types when upgrading. The HTTP budget applies
to Seikika. It cannot restrict network activity by the programs.

## Compare two visible inventories

Use the [staging pair](../cloudflare-containers/sql-staging/README.md).
Set `STAGE_URL` and `READER_URL` to trusted HTTPS origins. Inject the two
tokens separately as `SEIKIKA_SQL_STAGE_TOKEN` and
`SEIKIKA_SQL_READER_TOKEN` through your secret manager.

```sh
seikika sql --checks examples/sql-standards/governance.yaml \
  --child stage="$STAGE_URL" --child reader="$READER_URL" \
  --scorecard github-app-hygiene --budget 4
```

Expect exit 1, four passes, two failures for Checkout Web and one unknown
for Legacy Tool. Verify five full subjects and two restricted subjects.
Each join includes portal, snapshot and subject. If you already have
a private capture of both child relations, use `--from FILE` in place
of the child and scorecard options. Stop if visible membership changes.
An empty or filtered response cannot prove the intended access policy.

## Tool permissions

Codex reviewed these tools on 2026-12-31 for local synthetic queries using
unmodified clients in separate processes. [DuckDB 1.4.3](https://github.com/duckdb/duckdb/blob/v1.4.3/LICENSE)
and [StackQL 1.2.1139](https://github.com/stackql/stackql/blob/v1.2.1139/LICENSE)
permit this use under MIT. [Steampipe 2.6.0](https://github.com/turbot/steampipe/blob/v2.6.0/LICENSE)
permits running the unmodified client under AGPLv3 section 2. This trial
distributes no client or plugin, modifies no provider and offers no network
service. Retain upstream notices. Review plugin licenses, account terms
and data access separately before extending this scope.

## Run DuckDB as the engine

This exercise uses the same local DuckDB CLI and Node 24. One process
produces a row via `--source`. Another evaluates the SQL over that row
through the [v1 protocol](../../crates/seikika-cli/README.md#connect-a-separate-engine).
Review the example and executable paths before running them.

```sh
work=$(mktemp -d)
printf '#!/bin/sh\nexec "%s" "%s" "%s"\n' "$(command -v node)" \
  "$PWD/examples/sql-standards/duckdb-engine.mjs" "$(command -v duckdb)" > "$work/engine"
chmod 700 "$work/engine"
seikika sql --engine process --engine-command "$work/engine" --budget 0 \
  --source probe=examples/sql-standards/duckdb.json --standard probe \
  --capture "$work/result.json" \
  'SELECT id AS subject, healthy AS passed FROM byo.probe ORDER BY id'
seikika sql --engine sqlite --replay "$work/result.json"
```

Expect one pass for `fixture` and zero HTTP reads from Seikika. Add
`--explain` in place of `--capture FILE` to see the two planned adapter
invocations without running either tool. Keep this example to trusted,
single-line fixture queries and small inputs up to 1 MiB. It uses DuckDB
safe mode with an in-memory database. The demonstration infers column
types from non-null values and assumes JavaScript-safe integers. Use
explicit types and lossless integer handling for production adapters.
