# Federate portals through DX custom tables, signed by GitHub and published with Pages

Acme's teams already use [DX](https://getdx.com) for engineering metrics, and run CI on GitHub
Actions. This example gives them Seikika portals without a server, a Postgres of their own or a
change to Seikika:

- Each **team repository** scores itself in a GitHub Actions workflow, deploys the report to its
  own GitHub Pages site, and stores the same `report.json` in DX custom tables, signed by GitHub.
- The **organization's repository** builds its portal on a schedule from each team's newest
  publication that GitHub signed for that team's repository, and deploys it to GitHub Pages.
- **DX** queries the same tables: a scorecard check can require a Seikika level, and Data Studio
  can join levels with DX's own pull request data.

This is about a tool, not the box. `seikika_dx.py` is a fitting between two tools that know
nothing of each other: Seikika reads its children through the `command` transport of
`federation.reportSources` ([federated storage design](../../docs/design/federated-storage.md)
§5), and DX custom tables are plain Postgres tables in the `custom` schema of a DX Data Cloud
database ([DX documentation](https://docs.getdx.com/custom-tables/)). The fitting uses only the
Python standard library and `psql`, which GitHub's Ubuntu runners already have. Why a portal's
identity is its repository, and how that could serve federation beyond DX, is in
[portal identity](../../docs/design/portal-identity.md).

```text
team repo ── push to main ──► GitHub Actions ─┬─► GitHub Pages: the team's report
   (id-token: write)                           └─► seikika_dx.py publish ──► DX custom.seikika_*
                                                    token: repo id, run, report SHA-256  │
                                                                                         ▼
org repo ── hourly ──► GitHub Actions: seikika report ── command ── seikika_dx.py read (verify)
                        └─► GitHub Pages: the organization's portal
DX scorecards and Data Studio ── SQL ──► custom.seikika_v1_levels, custom.seikika_v1_rule_outcomes
```

| Path | What it is |
|---|---|
| [`seikika_dx.py`](seikika_dx.py) | The fitting: `publish`, `read`, `audit`, `check` and `migrate` |
| [`shared/standards.yaml`](shared/standards.yaml) | The standard every team runs: a README and CODEOWNERS at bronze, team owners and a licence at silver |
| [`payments/`](payments/seikika.yaml), [`platform/`](platform/seikika.yaml) | Two team portals, with fixtures of what their repositories contain |
| [`org/seikika.yaml`](org/seikika.yaml) | The organization's portal: one command source per team, pinned to its repository |
| [`workflows/team.yml`](workflows/team.yml), [`workflows/org.yml`](workflows/org.yml) | The GitHub Actions workflows |
| [`acceptance.py`](acceptance.py) | Runs all of it, and attacks it, against stand-ins for DX and GitHub |

## A shared database is a contract

Every team's workflow and every reader meet in one database, with no service in front of it. That
is the integration-database pattern, which Martin Fowler warns against: its schema has to take
every client into account, so no client can change it alone. This example keeps the pattern,
because DX is where the data has to be, and adds the discipline that makes it hold:

| Principle | Where it comes from | Here |
|---|---|---|
| Know who wrote each row | Workload identity: GitHub signs an OIDC token for a job | Rows are keyed by the token's `repository_id`; the token is stored and re-verified by readers |
| Bind the claim to the data | RFC 8725 §3.9: check the audience | The token's audience is the SHA-256 of "portal + report digest + contract v1" |
| A recorded, append-only schema history | Flyway's schema history table and checksums | `custom.seikika_dx_migrations`; an edited migration stops every client |
| Clients of different versions at once | Schema-registry compatibility levels | Each migration records the oldest writer and reader it still supports |
| A stable read interface | Database views as an API; expand and contract | Queries read `custom.seikika_v1_*`; Postgres refuses to drop or retype a view's columns |
| Tolerant readers | Fowler's TolerantReader | Readers name their columns; columns a newer writer appends are ignored |
| Integrity in the database | Constraints rather than conventions | Checks on names, digests, sizes and the signed/unsigned shape; foreign keys cascade a publication's rows |

## Run it locally

From a source checkout, with the CLI built (`cargo build -p seikika-cli`), score one team from
its fixtures:

```sh
target/debug/seikika report examples/dx-federation/payments --fixtures
```

The report shows `repo-hygiene (bronze: 1, silver: 1)`: `acme/ledger` misses silver because its
CODEOWNERS mixes a team with a person and it has no licence.

To run the whole example, you need Postgres 16 binaries (`PGBIN`, default
`/usr/lib/postgresql/16/bin`), `psql`, `openssl` and `jq`. No DX account, GitHub account or
network is needed:

```sh
python3 examples/dx-federation/acceptance.py
```

It starts a Postgres set up the way DX describes its database: password login, a `custom`
schema, a `read_write` user that may create tables there, and a `read` user. It also starts a
stand-in for GitHub's OIDC provider, with an OpenID configuration, a JWKS and the token endpoint
a job calls, signing with keys made by `openssl`. Both teams publish, the organization's portal
reads them back, and the SQL on this page runs as the `read` user. Then the script forges,
replays, reorders and edits publications, rotates GitHub's key and evolves the schema. Success
ends with `31 passed, 0 failed`. Set `KEEP=1` to keep its files.

## Set it up for your organization

1. **Create two DX DB users.** In DX, open Admin, then DB Access, then DB Users. Create one with
   `read_write` scope for publishing and one with `read` scope for reading. Each user's
   connection string has the form `postgres://USER:PASSWORD@CUSTOMER.UID.db.getdx.net:PORT/DATABASE`.
   Use the host name, which is stable, rather than its IP address, which is not.
2. **Store them as GitHub secrets.** Store the `read_write` URL as the organization secret
   `DX_DATACLOUD_WRITE_URL` and limit it to the team repositories that publish. Store the
   `read` URL as `DX_DATACLOUD_READ_URL` in the organization's repository.
3. **Add a portal to each team repository.** Copy a team portal to `.seikika/seikika.yaml` and
   give it the team's name. Replace the `include` with your standards: a copied file or a
   [git package](../../docs/design/packages.md) that every team pins. Copy `workflows/team.yml` to
   `.github/workflows/seikika.yml` and replace `ACTION_SHA` with a full commit SHA of
   `seikika/seikika`. The build job needs `id-token: write`; nothing else in it uses the token.
4. **Turn on GitHub Pages** in each repository, with GitHub Actions as the source.
5. **Add the organization's portal.** In the organization's repository, copy `org/seikika.yaml`
   to `.seikika/seikika.yaml`, with one source per team. Pin each source to its repository's id,
   from `gh api repos/OWNER/NAME --jq .id`. Copy `workflows/org.yml` to
   `.github/workflows/seikika.yml`.
6. **Check the first runs.** A team run logs
   `published payments as acme/payments generation RUN_ID attempt 1: 2 levels, 8 rule outcomes`.
   The first publish creates the tables. In the organization's run, "Every team was read" prints
   no warnings and the audit job passes. `python3 seikika_dx.py check` with the `read` URL shows
   the contract the database holds.

## Who may write what

A publish in GitHub Actions asks GitHub for an OIDC token, the same kind a cloud provider accepts
through workload identity federation. Its audience is `seikika-dx:v1:` followed by the SHA-256 of a
statement naming the portal and the report's SHA-256, so GitHub's signature covers this report and
nothing else. The fitting verifies the token as a relying party would (RS256 only, against the
issuer's published keys; issuer, audience, validity). Then it takes everything that identifies the
publication from the token's claims, never from its arguments:

| Column | Claim |
|---|---|
| `publisher` | `github:` and `repository_id`, which never changes when a repository is renamed |
| `generation`, `attempt` | `run_id` and `run_attempt` |
| `attested_at` | `iat`, the time GitHub signed it |
| `workflow`, `run_number`, `ref`, `event` | `workflow_ref`, `run_number`, `ref`, `event_name` |

So a workflow can write only under its own repository. `read` and `audit` check the same claims
again. A row is accepted only if all of these hold:

- GitHub's signature verifies.
- The audience matches the stored report's digest.
- Every column above equals its claim.
- The repository is the one the source names, and the id it pins.
- The ref, event and workflow are allowed: by default `refs/heads/main` from a push, a schedule
  or a manual run, by `.github/workflows/seikika.yml`.
- The signature is younger than `--max-age`.

| Who | What they try | What happens |
|---|---|---|
| A team's workflow, misconfigured or copied | Publishes as another team's portal | Its rows land under its own repository id. The other team's readers never see them |
| A branch, pull request or another workflow | Publishes an unreviewed report | Refused when written and when read |
| Anyone holding the `read_write` connection string | Edits a stored report | `read` refuses it (`does not match its SHA-256`), so that team is unavailable in the portal |
| The same | Forges a publication | No GitHub signature over its digest, so it is refused |
| The same | Replays another team's publication, or relabels an old one as new | The run, attempt, repository or time no longer matches the token, so it is refused |
| The same | Deletes or reorders newer publications | An older genuine report is served: a rollback, bounded by `--max-age` on GitHub's `iat` |
| The same | Edits the level or rule rows DX queries | DX sees the edit. `audit` reports it, and the team's next publish replaces it |
| Someone who recreates a deleted repository's name | Publishes as that name | A source pinned to the id ignores it. An unpinned source refuses both as ambiguous |
| GitHub | Rotates its signing key | Older tokens can no longer be checked and are refused until the team publishes again |

This is safety, not security. Every team holds a credential that can write any row, because DX
grants scopes to the whole schema. What the fitting adds is that honest mistakes cannot cross
between teams, and that the organization's portal shows only what GitHub signed. The level and
rule rows that DX queries are only as trustworthy as the database; `audit` checks them against the
signed reports.

The stored token is a live credential until it expires, which can be hours after it is issued.
Its audience is unique to one report, so no other relying party accepts it, but keep the tables
as private as the write credential. The publish step masks it in the job log.

## Ordering and freshness

A team's newest publication is the last one written, in the order of the `sequence` column, which
the database assigns under a lock for each portal. GitHub documents `run_id` as unique within a
repository, not as increasing, so it identifies a run but does not order runs.

- **A run that finishes after a newer run of the same workflow** is not published. The step logs
  `not published: a newer run of this workflow has already published` and succeeds.
- **A re-run** replaces its earlier attempt. A late earlier attempt is not published.
- **A second publish from the same attempt** is a no-op if the report is the same, and is refused
  if it differs.
- **A renamed workflow** starts its `run_number` again at 1 and still publishes, because the
  stale check compares runs of the same workflow file. A source pinned to the old file refuses
  the new one until the pin is changed.
- **Age is measured from GitHub's `iat`.** `published_at` is the database's clock and is not
  trusted.

## The contract

The fitting owns four tables and a ledger. Queries should read only the three views, which are
the stable interface:

| View | One row per | Columns |
|---|---|---|
| `custom.seikika_v1_publications` | Publication | `publisher`, `portal`, `generation`, `attempt`, `attested_at`, `published_at`, `repository`, `repository_id`, `workflow`, `run_number`, `ref`, `commit_sha`, `run_url`, `signed`, `report_sha256`, `sequence`, `current` |
| `custom.seikika_v1_levels` | Entity and scorecard in a publication | `publisher`, `portal`, `generation`, `attested_at`, `repository`, `signed`, `current`, `scorecard`, `entity`, `entity_kind`, `entity_key` (`acme/ledger`), `level`, `level_rank` (0 for `none`, then 1, 2… in that publication's scorecard order), `level_count` |
| `custom.seikika_v1_rule_outcomes` | Rule for an entity | as levels, then `rule`, `outcome` (`pass`, `fail`, `unknown`…), `evidence` (JSON) |

`current` marks each publisher's newest publication of each portal. `signed` is false only for
`publish --unsigned`, which exists for local runs. Every query below filters on both.

A database may be shared by teams pinned to different versions of the fitting, so a change must
say who can still use the database after it:

| Change | Example | How |
|---|---|---|
| Additive | A new nullable column, table or index; a column appended to a view | A new migration that keeps `min_writer` and `min_reader`. Older clients go on working, and `check` notes the new columns |
| Older writers would write wrong rows | A new `NOT NULL` column they do not fill | Raise `min_writer`. Older fittings refuse to publish (`needs a newer seikika_dx.py to act as a writer`) and still read |
| Older readers would misread | A changed meaning in a stored column | Raise `min_reader` too. Older fittings refuse to read |
| A view column changes meaning or type | `level_rank` counted from 1 | Expand and contract: add `custom.seikika_v2_*` next to v1, move the DX checks, then drop v1 in a later migration |

Migrations are never edited once shipped. A database whose migration differs from the fitting's
copy refuses every client (`migration 1 in the database differs`). `check` compares the ledger
and every column with the fitting and exits 2 on drift, so a column changed by hand is found
before a query misreads it.

## Use the results in DX

A DX scorecard check is SQL that returns one row with a `status` of `PASS`, `WARN` or `FAIL` and
an optional `output`. DX replaces `$entity_identifier` with the catalog entity's identifier. These
checks assume that a DX entity's identifier is the repository's name without its organization,
`ledger` for `acme/ledger`; adjust `'acme/' ||` to match your catalog. Each check returns a row
even for a repository that Seikika has not scored, because DX treats no rows as an error. When
two portals score the same repository, the repository's own portal wins.

A check that passes at silver, warns at bronze or when the score is over a week old, and fails
otherwise:

<!-- dx-sql: level-check -->
```sql
SELECT CASE WHEN l.level_rank IS NULL THEN 'FAIL'
            WHEN l.attested_at < NOW() - INTERVAL '8 days' THEN 'WARN'
            WHEN l.level_rank >= 2 THEN 'PASS'
            WHEN l.level_rank = 1 THEN 'WARN'
            ELSE 'FAIL' END AS status,
       CASE WHEN l.level_rank IS NULL THEN 'not scored by Seikika'
            WHEN l.attested_at < NOW() - INTERVAL '8 days'
              THEN l.level || ' (stale: scored ' || to_char(l.attested_at, 'YYYY-MM-DD') || ')'
            ELSE l.level END AS output
FROM (SELECT 1) AS one
LEFT JOIN LATERAL (
  SELECT v.level, v.level_rank, v.attested_at
  FROM custom.seikika_v1_levels v
  WHERE v.current AND v.signed AND v.scorecard = 'repo-hygiene'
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
  WHERE o.current AND o.signed AND o.scorecard = 'repo-hygiene' AND o.rule = 'has-license'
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
WHERE l.current AND l.signed AND l.scorecard = 'repo-hygiene'
  AND p.merged >= NOW() - INTERVAL '30 days'
GROUP BY l.level, l.level_rank
ORDER BY l.level_rank DESC;
```

The number of repositories at each level, by day. Each portal is counted on the days it
published, using its last generation of the day:

<!-- dx-sql: trend -->
```sql
WITH daily AS (
  SELECT DISTINCT ON (publisher, portal, attested_at::date)
         publisher, portal, generation, attested_at::date AS day
  FROM custom.seikika_v1_publications
  WHERE signed
  ORDER BY publisher, portal, attested_at::date, sequence DESC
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
| The job has no `id-token: write` | `no GitHub OIDC token: give the job permissions: id-token: write`, exit 2 |
| A publication was changed or forged in DX | `read` exits 1. That team is `unavailable` in the organization's portal, the workflow logs a warning, and the other teams are shown |
| A team has not published for seven days | The same, with `is older than 7d` |
| GitHub rotated its key since the last publish | The same, with `has no signing key`, until the team publishes again |
| No team can be read, or the read password is wrong | "Every team was read" fails, and the portal deployed last stays up |
| Level or rule rows differ from the signed report | The audit job fails and lists them |
| The database's contract is newer or edited | Exit 2 with what to do: update the fitting's SHA, or restore the migration |

The fitting replaces the database's host, user and password with `<host>`, `<user>` and
`<password>` in its errors, because an error appears in the organization's public report.

## Limits

- **Safety, not security,** as above. For security, take the write credential away from the
  teams: a small broker that alone holds it and accepts GitHub OIDC tokens, or the organization's
  workflow writing teams' signed reports that it fetched from their Pages sites.
- **Re-verification lasts as long as GitHub's key.** GitHub does not document how long a retired
  key stays in its JWKS. Teams that publish within `--max-age` are unaffected. GitHub artifact
  attestations, which use Sigstore, stay verifiable for longer. They are available on all plans
  for public repositories, and need GitHub Enterprise Cloud for private ones.
- **A static portal shows public sources only.** `seikika report` reads `audience: public`
  sources, and anyone who can open the Pages site sees them. On GitHub Enterprise Cloud, restrict
  the Pages site to the organization's members, or serve the portal with `seikika serve`, which
  reads the same command sources.
- **DX entity identifiers** are assumed to match repository names; change the checks' join if
  yours differ.
- **The stand-ins are not DX or GitHub.** They reproduce what DX and GitHub document. The
  acceptance script assumes that the `read` user can read tables the `read_write` user creates,
  that DX lets a DB user create views and run `\copy`, and that GitHub signs with RS256. Check
  these on your own instance with `check` and a first publish before relying on them.

Decisions and designs: [portal identity](../../docs/design/portal-identity.md),
[federated storage](../../docs/design/federated-storage.md) (the `command` transport, audiences and
digests), [publishing to GitHub Pages](../../npm/site/src/content/docs/operators/publish.md) and
[Seikika and tools](../../docs/design/seikika-and-tools.md) (a fitting between tools).
