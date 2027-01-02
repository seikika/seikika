# Federate portals through DX custom tables, published with GitHub Pages

Acme's teams already use [DX](https://getdx.com) for engineering metrics, and run CI on GitHub
Actions. This example gives them Seikika portals without a server or a Postgres of their own:

- Each **team repository** scores itself in a GitHub Actions workflow, deploys the report to its
  own GitHub Pages site, and stores the same `report.json` in DX custom tables. `seikika report`
  stamps the report with the repository's identity, which GitHub vouches for.
- The **organization's repository** builds its portal on a schedule from each team's newest
  publication, and deploys it to GitHub Pages. Its manifest pins each source to the repository,
  branch and workflow that may publish it.
- **DX** queries the same tables: a scorecard check can require a Seikika level, and Data Studio
  can join levels with DX's own pull request data.

This is about a tool, not the box. `seikika-dx` ([crate](../../crates/seikika-dx/README.md)) is a
fitting between two tools that know nothing of each other: Seikika reads its children through the `command` transport of
`federation.reportSources` ([federated storage design](../../docs/design/federated-storage.md)
§5), and DX custom tables are plain Postgres tables in the `custom` schema of a DX Data Cloud
database ([DX documentation](https://docs.getdx.com/custom-tables/)). The two hard parts are in
Seikika and work for any store: [portal identity](../../docs/design/portal-identity.md) says who
published a report, and a [schema contract](../../docs/design/schema-contracts.md) keeps a shared
database usable while its clients upgrade at different times. The fitting is one Rust binary that
Seikika's releases ship next to `seikika`; it needs no `psql`. It can write to DX directly, or run
as a [proxy](#a-proxy-in-front-of-dx) that alone holds the database's credential.

```text
team repo ── push to main ──► GitHub Actions: seikika report (id-token: write)
                               │  claims github:github.com/<repository id>; token verified, dropped
                               ├─► GitHub Pages: the team's report
                               └─► seikika-dx publish ──(or a proxy)──► DX custom.seikika_*
                                                                         │
org repo ── hourly ──► GitHub Actions: seikika report ── command ── seikika-dx read
                        │  pins each source's publisher, ref and workflow
                        └─► GitHub Pages: the organization's portal
DX scorecards and Data Studio ── SQL ──► custom.seikika_v1_levels, custom.seikika_v1_rule_outcomes
```

| Path | What it is |
|---|---|
| [`crates/seikika-dx`](../../crates/seikika-dx/README.md) | The fitting: `publish`, `read`, `audit`, `migrate`, `verify` and `serve` (the proxy) |
| [`schema-contract.yaml`](../../crates/seikika-dx/contract/schema-contract.yaml), [`migrations/`](../../crates/seikika-dx/contract/migrations/0001_v1.sql) | The tables' contract, built into `seikika-dx`: migrations, levels and the columns clients rely on |
| [`shared/standards.yaml`](shared/standards.yaml) | The standard every team runs: a README and CODEOWNERS at bronze, team owners and a licence at silver |
| [`payments/`](payments/seikika.yaml), [`platform/`](platform/seikika.yaml) | Two team portals with `portal.identity: {provider: github}`, and fixtures of what their repositories contain |
| [`org/seikika.yaml`](org/seikika.yaml) | The organization's portal: one command source per team, pinned to its publisher |
| [`workflows/team.yml`](workflows/team.yml), [`workflows/org.yml`](workflows/org.yml) | The GitHub Actions workflows |
| [`acceptance.py`](acceptance.py) | Runs all of it, and attacks it, against stand-ins for DX and GitHub |

The workflows need a Seikika release that includes `portal.identity` and `seikika-dx`.
They pin `seikika-version: 0.2.1`, which predates both; change the pin to the first release that
has them.

## A shared database is a contract

Every team's workflow and every reader meet in one database, with no service in front of it
unless you run the [proxy](#a-proxy-in-front-of-dx). That
is the integration-database pattern, which Martin Fowler warns against: its schema has to take
every client into account, so no client can change it alone. This example keeps the pattern,
because DX is where the data has to be, and adds the discipline that makes it hold:

| Principle | Where it comes from | Here |
|---|---|---|
| Know who wrote each row | Workload identity: GitHub signs an OIDC token for a job | `seikika report` verifies the token and stamps `publication.publisher`; rows are keyed by it |
| Store no credential | A bearer token is a credential until it expires | The token is dropped once verified. No token or signature is in the tables |
| Pin what you trust | Trust on configuration, not on a name | The organization's manifest pins each source's publisher id, `ref` and `workflow` |
| A recorded, append-only schema history | Flyway's schema history table and checksums | `schema-contract.yaml` and the ledger `custom.seikika_dx_migrations`, with each migration's SHA-256 |
| Clients of different versions at once | Schema-registry compatibility levels | Each migration states the oldest writer and reader level it still admits |
| A stable read interface | Database views as an API; expand and contract | Queries read `custom.seikika_v1_*`; `seikika contract verify` checks every declared column's type |
| Tolerant readers | Fowler's TolerantReader | Readers name their columns; columns a newer writer appends are ignored |
| Integrity in the database | Constraints rather than conventions | Checks on names, identities, digests and sizes; foreign keys cascade a publication's rows |

## Run it locally

From a source checkout, with the binaries built (`cargo build -p seikika-cli -p seikika-dx`), score one team from
its fixtures:

```sh
target/debug/seikika report examples/dx-federation/payments --fixtures
```

The report shows `repo-hygiene (bronze: 1, silver: 1)`: `acme/ledger` misses silver because its
CODEOWNERS mixes a team with a person and it has no licence. Outside GitHub Actions the report
names no publisher; `seikika identity examples/dx-federation/payments` says so and exits 1.

To run the whole example, you need Postgres 16 binaries (`PGBIN`, default
`/usr/lib/postgresql/16/bin`), `psql` (for the stand-in's setup), `openssl`, `git` and `jq`. No DX account, GitHub account or
network is needed:

```sh
python3 examples/dx-federation/acceptance.py
```

It starts a Postgres set up the way DX describes its database: password login, a `custom`
schema, a `read_write` user that may create tables there, and a `read` user. It also starts a
stand-in for GitHub's OIDC provider, with an OpenID configuration, a JWKS and the token endpoint
a job calls, signing with keys made by `openssl`. The real `seikika report` builds each team's
report in a GitHub Actions environment, both teams publish, the organization's portal reads them
back, and the SQL on this page runs as the `read` user. Then the script forges tokens, publishes
from other repositories and branches, relabels and edits rows, reorders runs, runs
`seikika-dx serve` as a proxy and attacks it, and evolves the schema. Success ends with
`40 passed, 0 failed`. Set `KEEP=1` to keep its files.

## Set it up for your organization

1. **Create two DX DB users.** In DX, open Admin, then DB Access, then DB Users. Create one with
   `read_write` scope for publishing and one with `read` scope for reading. Each user's
   connection string has the form `postgres://USER:PASSWORD@CUSTOMER.UID.db.getdx.net:PORT/DATABASE`.
   Use the host name, which is stable, rather than its IP address, which is not.
2. **Store them as GitHub secrets.** Store the `read_write` URL as the organization secret
   `DX_DATACLOUD_WRITE_URL` and limit it to the team repositories that publish. Store the
   `read` URL as `DX_DATACLOUD_READ_URL` in the organization's repository.
3. **Add a portal to each team repository.** Copy a team portal to `.seikika/seikika.yaml` and
   give it the team's name. Keep `identity: {provider: github}`. Replace the `include` with your
   standards: a copied file or a [git package](../../docs/design/packages.md) that every team
   pins. Copy `workflows/team.yml` to `.github/workflows/seikika.yml` and replace `ACTION_SHA`
   with a full commit SHA of `seikika/seikika`. The build job needs `id-token: write`, which
   `seikika report` uses to ask GitHub who is publishing.
4. **Turn on GitHub Pages** in each repository, with GitHub Actions as the source.
5. **Add the organization's portal.** In the organization's repository, copy `org/seikika.yaml`
   to `.seikika/seikika.yaml`, with one source per team. Set each source's `--publisher` and its
   `publisher.id` to `github:github.com/` and the repository's id, from
   `gh api repos/OWNER/NAME --jq .id`. Copy `workflows/org.yml` to `.github/workflows/seikika.yml`.
6. **Check the first runs.** A team run logs
   `published payments as github:github.com/ID (github-oidc) generation RUN_ID attempt 1: 2 levels, 8 rule outcomes`.
   The first publish creates the tables. In the organization's run, "Every team was read" prints
   no warnings and the audit job passes. With the `read` URL in `DX_DATACLOUD_URL`,
   `seikika-dx verify --as reader` shows the level the database is at.

## Identity: who published each report

The team portal declares `portal.identity: {provider: github}`. In GitHub Actions,
`seikika report` asks GitHub for an OIDC token with the audience `seikika`, verifies it against
GitHub's published keys (RS256 only; issuer, audience, validity), and stamps the report with what
the token says. Then it drops the token. A job without `id-token: write` falls back to the
variables the runner sets, such as `GITHUB_REPOSITORY_ID`, and says so with
`via: github-environment`. A token that does not verify fails the build.

```json
"publication": {"portal": "payments", "publisher": {
  "id": "github:github.com/812345601", "via": "github-oidc",
  "attributes": {"repository": "acme/payments", "ref": "refs/heads/main",
                 "workflow": ".github/workflows/seikika.yml", "event": "push",
                 "run": "7000010", "runNumber": "10", "attempt": "1", "sha": "…"}}}
```

`publish` refuses a report without a publisher, and takes every column that identifies the
publication from that block, never from its own arguments:

| Column | From `publication.publisher` |
|---|---|
| `publisher` | `id`: `github:`, the server's host and `repository_id`, which never changes when a repository is renamed |
| `via` | `via`: `github-oidc` or `github-environment` |
| `generation`, `attempt` | `run` and `attempt`. A provider without numeric runs gets a generation from the report's SHA-256 (its first 63 bits), so the same bytes publish once |
| `run_number`, `workflow`, `ref`, `event`, `repository`, `commit_sha` | `runNumber`, `workflow`, `ref`, `event`, `repository`, `sha` |

Readers check identity twice. `seikika-dx read --publisher ID` returns a publisher's newest
row only if the stored bytes match their SHA-256 and name that same publisher. The organization's
manifest then pins each source, and Seikika refuses any publication whose publisher differs:

```yaml
publisher:
  id: github:github.com/812345601
  attributes: {ref: refs/heads/main, workflow: .github/workflows/seikika.yml}
```

| Who | What they try | What happens |
|---|---|---|
| A team's workflow, misconfigured or copied | Publishes as another team's portal | Its rows land under its own publisher. The other team's source never reads them |
| A branch or another workflow of the same repository | Publishes an unreviewed report | It becomes that publisher's newest row. The pin refuses it (`published with ref refs/heads/feature, not the pinned refs/heads/main`), so the team is unavailable until main publishes again |
| Anyone holding the `read_write` connection string | Edits a stored report | `read` refuses it (`does not match its SHA-256`), so that team is unavailable in the portal |
| The same | Relabels another repository's row as this team's | `read` refuses it: the report names another publisher |
| The same | Deletes or reorders newer publications | An older genuine report is served: a rollback |
| The same | Writes a report that names this team and recomputes its digest | Accepted. Nothing in the database can tell |
| The same | Edits the level or rule rows DX queries | DX sees the edit. `audit` reports it, and the team's next publish replaces it |
| A source's command pointed at another publisher | Reads the wrong team | The pin refuses it (`published by …, not the pinned …`) |
| Someone who recreates a deleted repository's name | Publishes as that name | It gets a new repository id, so the pins ignore it |

Written directly, this is safety, not security. Every team holds a credential that can write any
row, because DX grants scopes to the whole schema, and the database keeps no evidence that a
reader could check later: storing GitHub's token for that would put a bearer credential in a
table. What direct mode adds is that honest mistakes cannot cross between teams or branches, and
that the organization's portal shows only what its manifest pins. For security, take the write
credential away from the teams with the [proxy](#a-proxy-in-front-of-dx).

## A proxy in front of DX

`seikika-dx serve` is the same binary, run as a small HTTP service that alone holds the
`read_write` credential. Teams and the organization's portal send it an OIDC ID token minted for
it, from the job that built the report, instead of a database URL. The rows the proxy writes are
the rows a direct publish writes, so DX's checks and the organization's pins do not change. Run it
on Cloud Run, in a container next to `seikika serve`, or as a step in a trusted CI job; the
[design](../../docs/design/dx-proxy.md) covers each.

```yaml
# policy.yaml: nothing is allowed that it does not name
audience: https://dx-proxy.acme.example     # tokens for `seikika report` (aud: seikika) are refused
issuers:
  - {provider: github, issuer: https://token.actions.githubusercontent.com, authority: github.com}
publishers:
  - id: github:github.com/812345601         # acme/payments, by repository id
    portals: [payments]
    attributes: {ref: refs/heads/main, workflow: .github/workflows/seikika.yml, event: push}
readers:
  - id: github:github.com/812345700         # the organization's repository
    attributes: {ref: refs/heads/main}
keep: 90
limits: {requestsPerMinute: 600}            # per caller, the default
```

```sh
DX_DATACLOUD_URL='postgres://…?sslmode=verify-full&sslrootcert=system' \
  seikika-dx serve --policy policy.yaml          # listens on $PORT, or 8080
seikika-dx serve --check --policy policy.yaml    # in CI: the policy alone, no database
```

In a team's workflow, set the organization variable `DX_PROXY_URL` and drop the secret;
`seikika-dx publish` then asks GitHub for a token with that audience (`id-token: write`). On
GitLab CI, declare `id_tokens: {DX_ID_TOKEN: {aud: https://dx-proxy.acme.example}}` and add a
`{provider: gitlab, …}` issuer.

| Request | Who | What the proxy checks |
|---|---|---|
| `POST /v1/publications` | A publisher | The token (signature, issuer from the policy, its own audience, expiry), then the policy (repository id, portal, `ref`, `workflow`, `event`), then that the report agrees with the token. Every column comes from the token |
| `GET /v1/publications/{portal}?publisher=ID` | A reader | The token and the reader list; the client checks the digest and publisher again |
| `GET /v1/audit` | A reader | As `seikika-dx audit` |
| `GET /healthz`, `/readyz` | Anyone | Liveness; readiness reaches the database |

A token is good for one run's attempt: replayed with the same report it changes nothing, and with
another report it is refused with 409. Bodies are capped at 16 MiB before they are read, every
request has a deadline, and each request is logged as one JSON line without its token. A caller
over its limit gets 429, and while GitHub's keys cannot be fetched a token the proxy has not seen
the keys for gets 503; both carry `Retry-After`, and the client retries them, and a proxy that is
restarting, up to four times.

## Ordering and freshness

A team's newest publication is the last one written, in the order of the `sequence` column, which
the database assigns under a lock for each publisher and portal. GitHub documents `run_id` as
unique within a repository, not as increasing, so it identifies a run but does not order runs.

- **A run that finishes after a newer run of the same workflow** is not published. The step logs
  `not published: a newer run of this workflow has already published` and succeeds.
- **A re-run** replaces its earlier attempt. A late earlier attempt is not published.
- **A second publish from the same attempt** is a no-op if the report is the same, and is refused
  if it differs.
- **Freshness** is Seikika's: each source sets `maxStaleness: 7d`. DX checks use `published_at`,
  the database's clock.

## The contract

[`schema-contract.yaml`](../../crates/seikika-dx/contract/schema-contract.yaml) declares the schema (`custom`), the ledger
(`seikika_dx_migrations`), an append-only list of migrations, and every table and view clients
rely on, with each column's type as Postgres's `format_type` prints it. A client's **level** is
the id of the newest migration in the file it ships with; this fitting is at level 1.

| Command | When | What it checks |
|---|---|---|
| `seikika contract check schema-contract.yaml --against BASE` | Before merge, offline; CI runs it for every `*schema-contract.yaml` as `mise run check:schema-contracts` | Ids count up, levels never fall, files exist, applied migrations are unchanged, and every breaking change raises a level |
| `seikika contract migrate … --database-url-env DX_DATACLOUD_URL` | Before each publish, in its own transaction | Applies missing migrations with their ledger rows under the contract's exclusive lock, refuses drift, then verifies as a writer |
| `seikika contract verify … --as reader` | By hand, or in a check | The ledger admits this level, and every declared column exists with its type |
| `seikika contract guard … --as writer` | First in each `publish`, `read` and `audit` transaction | Takes the contract's lock shared, and fails with `seikika-contract: …` unless the ledger admits this level |

Queries should read only the three views, which are the stable interface:

| View | One row per | Columns |
|---|---|---|
| `custom.seikika_v1_publications` | Publication | `publisher`, `portal`, `generation`, `attempt`, `published_at`, `via`, `repository`, `ref`, `workflow`, `event`, `run_number`, `commit_sha`, `report_sha256`, `sequence`, `current` |
| `custom.seikika_v1_levels` | Entity and scorecard in a publication | `publisher`, `portal`, `generation`, `published_at`, `repository`, `current`, `scorecard`, `entity`, `entity_kind`, `entity_key` (`acme/ledger`), `level`, `level_rank` (0 for `none`, then 1, 2… in that publication's scorecard order), `level_count` |
| `custom.seikika_v1_rule_outcomes` | Rule for an entity | as levels without `entity_kind`, `level` and its rank, then `rule`, `outcome` (`pass`, `fail`, `unknown`…), `evidence` (JSON) |

`current` marks each publisher's newest publication of each portal.

A database may be shared by teams pinned to different versions of the fitting, so each migration
says who can still use the database after it:

| Change | Example | How |
|---|---|---|
| Additive | A new nullable column, table or index; a column appended to a view | A new migration that keeps `minWriter` and `minReader`. Older clients go on working |
| Older writers would write wrong rows | A new `NOT NULL` column they do not fill | `minWriter` = the migration's id. Older fittings refuse to publish (`the store needs a writer at contract level 3 or later`) and still read |
| Older readers would misread | A changed meaning in a stored column | `minReader` too. Older fittings refuse to read |
| A view column changes meaning or type | `level_rank` counted from 1 | Expand and contract: add `custom.seikika_v2_*` next to v1, move the DX checks, then drop v1 in a later migration |

Migrations are never edited once shipped: `check --against` refuses it in review, and a database
whose ledger has another checksum refuses every client (`migration 1 of seikika-dx drifted`).
A column changed by hand makes `verify` refuse (`seikika_v1_rule_outcomes.evidence is jsonb, not text`)
before a query misreads it.

## Use the results in DX

A DX scorecard check is SQL that returns one row with a `status` of `PASS`, `WARN` or `FAIL` and
an optional `output`. DX replaces `$entity_identifier` with the catalog entity's identifier. These
checks assume that a DX entity's identifier is the repository's name without its organization,
`ledger` for `acme/ledger`; adjust `'acme/' ||` to match your catalog. Each check returns a row
even for a repository that Seikika has not scored, because DX treats no rows as an error. Every
query lists the publishers the organization's manifest pins, because any repository holding the
write credential can publish. When two of them score the same repository, the repository's own
portal wins.

A check that passes at silver, warns at bronze or when the score is over a week old, and fails
otherwise:

<!-- dx-sql: level-check -->
```sql
SELECT CASE WHEN l.level_rank IS NULL THEN 'FAIL'
            WHEN l.published_at < NOW() - INTERVAL '8 days' THEN 'WARN'
            WHEN l.level_rank >= 2 THEN 'PASS'
            WHEN l.level_rank = 1 THEN 'WARN'
            ELSE 'FAIL' END AS status,
       CASE WHEN l.level_rank IS NULL THEN 'not scored by Seikika'
            WHEN l.published_at < NOW() - INTERVAL '8 days'
              THEN l.level || ' (stale: scored ' || to_char(l.published_at, 'YYYY-MM-DD') || ')'
            ELSE l.level END AS output
FROM (SELECT 1) AS one
LEFT JOIN LATERAL (
  SELECT v.level, v.level_rank, v.published_at
  FROM custom.seikika_v1_levels v
  WHERE v.current AND v.scorecard = 'repo-hygiene'
    AND v.publisher IN ('github:github.com/812345601', 'github:github.com/812345602')
    AND v.entity_key = 'acme/' || $entity_identifier
  ORDER BY v.entity_key = v.repository DESC, v.level_rank DESC
  LIMIT 1
) AS l ON true;
```

A check on one rule, with the rule's evidence as the output:

<!-- dx-sql: rule-check -->
```sql
SELECT CASE WHEN r.outcome = 'pass' THEN 'PASS'
            WHEN r.outcome IS NULL OR r.outcome = 'fail' THEN 'FAIL'
            ELSE 'WARN' END AS status,
       COALESCE(r.evidence::jsonb ->> 0, r.outcome, 'not scored by Seikika') AS output
FROM (SELECT 1) AS one
LEFT JOIN LATERAL (
  SELECT o.outcome, o.evidence
  FROM custom.seikika_v1_rule_outcomes o
  WHERE o.current AND o.scorecard = 'repo-hygiene' AND o.rule = 'has-license'
    AND o.publisher IN ('github:github.com/812345601', 'github:github.com/812345602')
    AND o.entity_key = 'acme/' || $entity_identifier
  ORDER BY o.entity_key = o.repository DESC
  LIMIT 1
) AS r ON true;
```

In Data Studio, the median time to merge over 30 days at each level. This joins on DX's `repos`
and `github_pulls` tables; `open_to_merge` is in seconds:

<!-- dx-sql: merge-time -->
```sql
SELECT l.level,
       count(DISTINCT r.id) AS repositories,
       count(*) AS merged_pulls,
       round((percentile_cont(0.5) WITHIN GROUP (ORDER BY p.open_to_merge) / 3600)::numeric, 1)
         AS median_hours_to_merge
FROM custom.seikika_v1_levels l
JOIN repos r ON r.source = 'github' AND r.organization || '/' || r.name = l.entity_key
JOIN github_pulls p ON p.repository_id = r.source_table_id
WHERE l.current AND l.scorecard = 'repo-hygiene'
  AND l.publisher IN ('github:github.com/812345601', 'github:github.com/812345602')
  AND p.merged >= NOW() - INTERVAL '30 days'
GROUP BY l.level, l.level_rank
ORDER BY l.level_rank DESC;
```

The number of repositories at each level, by day. Each portal is counted on the days it
published, using its last publication of the day:

<!-- dx-sql: trend -->
```sql
WITH daily AS (
  SELECT DISTINCT ON (publisher, portal, published_at::date)
         publisher, portal, generation, published_at::date AS day
  FROM custom.seikika_v1_publications
  WHERE publisher IN ('github:github.com/812345601', 'github:github.com/812345602')
  ORDER BY publisher, portal, published_at::date, sequence DESC
)
SELECT d.day, l.level, count(*) AS repositories
FROM daily d
JOIN custom.seikika_v1_levels l
  ON l.publisher = d.publisher AND l.portal = d.portal AND l.generation = d.generation
WHERE l.scorecard = 'repo-hygiene'
GROUP BY d.day, l.level, l.level_rank
ORDER BY d.day, l.level_rank DESC;
```

## When something fails

| What happens | What you see |
|---|---|
| A team's publish cannot reach DX, or its user lacks `read_write` | The team's run fails at the publish step with exit 2. Its own Pages site is not deployed, and DX keeps its previous publication |
| The portal declares no `portal.identity` | `publish` exits 1: `names no publisher: set portal.identity` |
| GitHub's token does not verify | `seikika report` fails (`portal identity: …`) in the build step; nothing is published |
| A publication was changed in DX, or a row relabelled | `read` exits 1. That team is `unavailable` in the organization's portal, the workflow logs a warning, and the other teams are shown |
| A team's newest publication is from another branch or workflow | The same, with the pin's message, until main publishes again |
| No team can be read, or the read password is wrong | "Every team was read" fails, and the portal deployed last stays up |
| Level or rule rows differ from the stored report, or two publishers score one entity | The audit job fails and lists them |
| The database's contract needs a newer fitting | Exit 1, `the contract refuses this client: …`. Update the Seikika release |
| The proxy refuses a token or the policy refuses a publisher | Exit 1 with the proxy's reason, such as `the token's event is pull_request, not push` |
| The proxy is restarting, over its limit or cannot reach GitHub's keys | The client retries after 2, 4 and 8 s, or the proxy's `Retry-After`, then exits 2 with the last answer |
| An applied migration's checksum differs | Exit 1, `drifted` or `ledger.drift`. Restore the migration, or the ledger row |

The fitting replaces the database's host, user and password in its errors, because an error
appears in the organization's public report.

## Limits

- **Direct mode is safety, not security,** as above; the proxy is security against teams, not
  against whoever holds the proxy's credential or DX's admin. Seikika's
  [portal identity design](../../docs/design/portal-identity.md) §5 describes evidence a reader
  can check without a stored credential, such as a signature.
- **Verify the database's certificate.** The DX fitting now defaults to
  `sslmode=verify-full`. Before upgrading, test the connection with
  `?sslmode=verify-full&sslrootcert=system`. Use the certified hostname
  and, for a private CA, set `sslrootcert` to its PEM file on the runner.
  An explicit `sslmode=require` encrypts traffic but accepts an untrusted
  certificate, which can expose credentials to an impersonator.
- **Freshness needs the report's `publication.asOf`.** `maxStaleness` measures the age of a
  source's data from it, and a report built by `seikika report` does not carry one yet, so an old
  publication reads as fresh in the organization's portal. The DX checks above use
  `published_at` instead.
- **A static portal shows public sources only.** `seikika report` reads `audience: public`
  sources, and anyone who can open the Pages site sees them. On GitHub Enterprise Cloud, restrict
  the Pages site to the organization's members, or serve the portal with `seikika serve`, which
  reads the same command sources.
- **DX entity identifiers** are assumed to match repository names; change the checks' join if
  yours differ.
- **The stand-ins are not DX or GitHub.** They reproduce what DX and GitHub document. The
  acceptance script assumes that the `read` user can read tables the `read_write` user creates,
  that DX lets a DB user create views, take advisory locks and run `\copy`, and that GitHub signs
  with RS256. Check these on your own instance with `seikika contract verify` and a first publish
  before relying on them.

Decisions and designs: [portal identity](../../docs/design/portal-identity.md),
[schema contracts](../../docs/design/schema-contracts.md),
[federated storage](../../docs/design/federated-storage.md) (the `command` transport, audiences and
digests), [publishing to GitHub Pages](../../npm/site/src/content/docs/operators/publish.mdx) and
[Seikika and tools](../../docs/design/seikika-and-tools.md) (a fitting between tools).
