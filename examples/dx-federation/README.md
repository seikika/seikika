# Federate portals through DX custom tables, published with GitHub Actions and Pages

Acme's teams already use [DX](https://getdx.com) for engineering metrics, and run CI on GitHub
Actions. This example gives them Seikika portals without a server, a Postgres of their own or a
change to Seikika:

- Each **team repository** scores itself in a GitHub Actions workflow, deploys the report to its
  own GitHub Pages site, and stores the same `report.json` in DX custom tables.
- The **organization's repository** builds its portal on a schedule by reading each team's newest
  publication back out of DX, and deploys it to GitHub Pages.
- **DX** queries the same tables: a scorecard check can require a Seikika level, and Data Studio
  can join levels with DX's own pull request data.

This is about a tool, not the box. `seikika_dx.py` is a fitting between two tools that know
nothing of each other: Seikika reads its children through the `command` transport of
`federation.reportSources` ([federated storage design](../../docs/design/federated-storage.md)
§5), and DX custom tables are plain Postgres tables in the `custom` schema of a DX Data Cloud
database ([DX documentation](https://docs.getdx.com/custom-tables/)). The fitting uses only the
Python standard library and `psql`, which GitHub's Ubuntu runners already have.

```text
team repo (payments) ── push ──► GitHub Actions ─┬─► GitHub Pages: the team's report
                                                  └─► seikika_dx.py publish ──► DX custom.seikika_*
team repo (platform) ── push ──► (the same)                                         │
                                                                                    ▼
org repo ── hourly ──► GitHub Actions: seikika report ── command source ── seikika_dx.py read
                         └─► GitHub Pages: the organization's portal
DX scorecards and Data Studio ── SQL ──► custom.seikika_levels, custom.seikika_rule_outcomes
```

| Path | What it is |
|---|---|
| [`seikika_dx.py`](seikika_dx.py) | The fitting: `schema`, `publish` and `read` |
| [`shared/standards.yaml`](shared/standards.yaml) | The standard every team runs: a README and CODEOWNERS at bronze, team owners and a licence at silver |
| [`payments/`](payments/seikika.yaml), [`platform/`](platform/seikika.yaml) | Two team portals, with fixtures of what their repositories contain |
| [`org/seikika.yaml`](org/seikika.yaml) | The organization's portal: one command source per team |
| [`workflows/team.yml`](workflows/team.yml), [`workflows/org.yml`](workflows/org.yml) | The GitHub Actions workflows |
| [`acceptance.py`](acceptance.py) | Runs all of it against a Postgres stand-in for DX |

## Run it locally

From a source checkout, with the CLI built (`cargo build -p seikika-cli`), score one team from
its fixtures:

```sh
target/debug/seikika report examples/dx-federation/payments --fixtures
```

The report shows `repo-hygiene (bronze: 1, silver: 1)`: `acme/ledger` misses silver because its
CODEOWNERS mixes a team with a person and it has no licence.

To run the whole example, you need Postgres 16 binaries (`PGBIN`, default
`/usr/lib/postgresql/16/bin`), `psql` and `jq`. No DX account and no network are needed:

```sh
python3 examples/dx-federation/acceptance.py
```

It starts a Postgres that is set up the way DX describes its database: password login, a
`custom` schema, a `read_write` user that may create tables there, and a `read` user. Both
team portals publish, and the organization's portal reads them back. The script runs the SQL on
this page and then breaks things on purpose. Success ends with `18 passed, 0 failed`. Set
`KEEP=1` to keep the database and the reports in the temporary directory it prints.

## Set it up for your organization

1. **Create two DX DB users.** In DX, open Admin, then DB Access, then DB Users. Create one with
   `read_write` scope for publishing and one with `read` scope for the organization's portal.
   Each user's connection string has the form
   `postgres://USER:PASSWORD@CUSTOMER.UID.db.getdx.net:PORT/DATABASE`. Use the host name, which
   is stable, rather than its IP address, which is not.
2. **Store them as GitHub secrets.** Store the `read_write` URL as the organization secret
   `DX_DATACLOUD_WRITE_URL` and limit it to the team repositories that publish. Store the
   `read` URL as `DX_DATACLOUD_READ_URL` in the organization's repository.
3. **Add a portal to each team repository.** Copy a team portal to `.seikika/seikika.yaml` and
   give it the team's name. Replace the `include` with your standards: a copied file or a
   [git package](../../docs/design/packages.md) that every team pins. Then copy
   `workflows/team.yml` to `.github/workflows/seikika.yml`. Replace `ACTION_SHA` with a full
   commit SHA of `seikika/seikika`, and `payments` with the portal's name.
4. **Turn on GitHub Pages** in each repository, with GitHub Actions as the source.
5. **Add the organization's portal.** In the organization's repository, copy `org/seikika.yaml`
   to `.seikika/seikika.yaml` and add one source per team. Copy `workflows/org.yml` to
   `.github/workflows/seikika.yml`.
6. **Check the first runs.** A team run logs
   `published payments generation 1: 2 levels, 8 rule outcomes`. In the organization's run, the
   "Every team was read" step should print no warnings. The first publish creates the tables;
   `python3 seikika_dx.py schema` creates them ahead of time.

`publish` stores generation `GITHUB_RUN_NUMBER`. It records the run's URL and commit, deletes any
earlier copy of that generation (so a re-run replaces it), and keeps the newest 90 generations
(`--keep 90`). `read` returns the highest generation, so a re-run of an old workflow run cannot
replace a newer report. Before printing the report, `read` checks its SHA-256. With
`--max-age 7d`, it refuses a report published more than seven days ago. The parent records the
digest of what it read in `children[].digest`.

## The tables

| Table | One row per | Columns a query needs |
|---|---|---|
| `custom.seikika_publications` | Portal and generation | `report` (the exact `report.json`), `sha256`, `published_at`, `source` (the run's URL), `commit_sha` |
| `custom.seikika_levels` | Entity and scorecard in a generation | `entity_key` (`acme/ledger`), `scorecard`, `level`, `level_rank` (0 for `none`, then 1, 2… in the scorecard's order) |
| `custom.seikika_rule_outcomes` | Rule for an entity | `entity_key`, `rule`, `outcome` (`pass`, `fail`, `unknown`…), `evidence` (JSON) |

All three are keyed by `portal` and `generation`. A query reads the newest generation of each
portal, as the queries below do.

## Use the results in DX

A DX scorecard check is SQL that returns one row with a `status` of `PASS`, `WARN` or `FAIL` and
an optional `output`. DX replaces `$entity_identifier` with the catalog entity's identifier. These
checks assume that a DX entity's identifier is the repository's name without its organization,
`ledger` for `acme/ledger`; adjust `'acme/' ||` to match your catalog. Each check returns a row
even for a repository that Seikika has not scored, because DX treats no rows as an error.

A check that passes at silver, warns at bronze and fails otherwise:

<!-- dx-sql: level-check -->
```sql
SELECT CASE WHEN l.level_rank >= 2 THEN 'PASS'
            WHEN l.level_rank = 1 THEN 'WARN'
            ELSE 'FAIL' END AS status,
       COALESCE(l.level, 'not scored by Seikika') AS output
FROM (SELECT 1) AS one
LEFT JOIN LATERAL (
  SELECT s.level, s.level_rank
  FROM custom.seikika_levels s
  WHERE s.scorecard = 'repo-hygiene'
    AND s.entity_key = 'acme/' || $entity_identifier
    AND s.generation = (SELECT max(p.generation) FROM custom.seikika_publications p
                        WHERE p.portal = s.portal)
  ORDER BY s.level_rank DESC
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
  FROM custom.seikika_rule_outcomes o
  WHERE o.scorecard = 'repo-hygiene' AND o.rule = 'has-license'
    AND o.entity_key = 'acme/' || $entity_identifier
    AND o.generation = (SELECT max(p.generation) FROM custom.seikika_publications p
                        WHERE p.portal = o.portal)
  LIMIT 1
) AS r ON true;
```

In Data Studio, the median time to merge over 30 days at each level. This joins on DX's `repos`
and `github_pulls` tables; `open_to_merge` is in seconds:

<!-- dx-sql: merge-time -->
```sql
WITH latest AS (
  SELECT s.entity_key, s.level, s.level_rank
  FROM custom.seikika_levels s
  JOIN (SELECT portal, max(generation) AS generation
        FROM custom.seikika_publications GROUP BY portal) n
    ON n.portal = s.portal AND n.generation = s.generation
  WHERE s.scorecard = 'repo-hygiene'
)
SELECT l.level,
       count(DISTINCT r.id) AS repositories,
       count(*) AS merged_pulls,
       round((percentile_cont(0.5) WITHIN GROUP (ORDER BY p.open_to_merge) / 3600)::numeric, 1)
         AS median_hours_to_merge
FROM latest l
JOIN repos r ON r.source = 'github' AND r.organization || '/' || r.name = l.entity_key
JOIN github_pulls p ON p.repository_id = r.source_table_id
WHERE p.merged >= NOW() - INTERVAL '30 days'
GROUP BY l.level, l.level_rank
ORDER BY l.level_rank DESC;
```

The number of repositories at each level, by day. Each portal is counted on the days it
published, using its last generation of the day:

<!-- dx-sql: trend -->
```sql
WITH daily AS (
  SELECT DISTINCT ON (portal, published_at::date) portal, generation, published_at::date AS day
  FROM custom.seikika_publications
  ORDER BY portal, published_at::date, generation DESC
)
SELECT d.day, s.level, count(*) AS repositories
FROM daily d
JOIN custom.seikika_levels s ON s.portal = d.portal AND s.generation = d.generation
WHERE s.scorecard = 'repo-hygiene'
GROUP BY d.day, s.level, s.level_rank
ORDER BY d.day, s.level_rank DESC;
```

## When something fails

| What happens | What you see |
|---|---|
| A team's publish cannot reach DX, or its user lacks `read_write` | The team's run fails at "Store the report in DX custom tables" with exit 2. Its own Pages site is not deployed, and DX keeps its previous generation |
| A publication was changed in DX after it was written | `read` exits 1 with `does not match its SHA-256`. The team's entry in the organization's portal is `unavailable`, the workflow logs a warning, and the other teams are still shown |
| A team has not published for seven days | The same, with `is older than 7d` |
| No team can be read, or the read password is wrong | "Every team was read" fails, and the portal deployed last stays up |

The fitting replaces the database's host, user and password with `<host>`, `<user>` and
`<password>` in its errors. This matters because an error appears in the organization's public
report.

## Limits

- **One `read_write` user can write every portal's rows.** DX grants scopes to the whole custom
  schema, not to individual tables. A team that holds the write secret could overwrite another
  team's publication with a valid digest. The SHA-256 detects later changes in DX, not a
  dishonest publisher. Limit the secret to the publishing repositories. For provenance, the
  `source` column links each publication to the run that wrote it.
- **A static portal shows public sources only.** `seikika report` reads `audience: public`
  sources, and anyone who can open the Pages site sees them. On GitHub Enterprise Cloud, restrict
  the Pages site to the organization's members. For per-person access, serve the organization's
  portal with `seikika serve`, which reads the same command sources.
- **Generations are per repository.** `GITHUB_RUN_NUMBER` orders runs of one workflow. If you
  rename or recreate the workflow, the count restarts. Publish under a new portal name, or pass
  `--generation`.
- **DX entity identifiers** are assumed to match repository names. If your catalog uses other
  identifiers, change the checks' join.
- **The stand-in is not DX.** The acceptance script reproduces what DX documents: the `custom`
  schema, the two scopes and the columns of `repos` and `github_pulls`. It assumes that the `read`
  user can read the tables the `read_write` user creates. Check that, and the queries, on your own
  DX instance before you rely on them.

Decisions and designs: [federated storage](../../docs/design/federated-storage.md) (the `command`
transport, audiences and digests), [publishing to GitHub Pages](../../npm/site/src/content/docs/operators/publish.md)
and [Seikika and tools](../../docs/design/seikika-and-tools.md) (a fitting between tools).
