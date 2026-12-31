---
date: 2026-12-31
---

# SQL launch review

## Candidate and review scope

I merged 26 commits from main through `fe23809c`. The release dry run
selected 0.22.0 from 0.21.0. The proposed version remains in a changeset.
The candidate with the final code changes is `e2b80a81`. The Linux debug
client used for the final checks had SHA-256
`8e05445ffeda792dbe3cd07e1bbb549f42442a7db0a6c7b31fbb45b036f381ed`.

The initial inventory is reproducible with
`git diff --name-status fe23809c 0704b535`. The 57 paths cover engine
code, adapters, tests, distribution, guides, benchmarks and rollout
evidence. I looked for a way to give a wrong verdict, a way to bypass a
boundary, a missing user path and missing evidence in each group.
I prioritized silent passes and authorization mistakes because a successful
exit can promote a release. Independent reviewers examined query semantics,
child permissions and release coverage. Separate reviewers challenged the
operator experiment before the run and judged the results afterward.

## What changed

- A live field renamed in a common table expression could trigger a second
  lookup under the alias. A default could turn degraded health into a pass.
  The planner now refreshes the schema after substituting a live value.
  The [tests](../../crates/seikika-cli/src/sql/tests.rs) include an alias
  colliding with a real field, aggregation, a window and a union.
- A masked child field could look absent to a query. A decision using
  that child now returns unknown, even when the projection omits the
  field. Previews stop. Lists retain the permitted fields. An unsupported
  JSON path also used to look absent. The [command tests](../../crates/seikika-cli/tests/sql.rs)
  check the restricted cases, clear controls and offline replay.
- The earlier staging test recorded a cold start above the 12 second
  per-request timeout. Child reads now get up to 45 seconds within the
  shared deadline. Other HTTP reads retain the 12 second cap.
- One Git author restricted the subprocess environment. In a separate
  check, changing only the inherited index changed the verdict for a
  fixed workspace. A hook can export the path to another checkout's
  index. The CLI now selects the requested checkout. The regression
  includes a passing and a failing repository. This choice also means
  a partial commit's temporary index is outside the scope of this scan.
- The [CLI reference](../../npm/site/src/content/docs/start/cli.mdx)
  starts with a local query. The [runbook](../design/sql-readiness.md)
  covers rollback to an existing job. CI now checks six probe results
  against the real checkout. The registry smoke script exercises passing
  and failing decisions starting with 0.22.

## Operator trial

The first design allowed a positive control to crash on missing input.
The independent challenge added a missing file followed by a healthy
policy. The revised design passed all six benchmark-authoring checks.
At the frozen revision, three SQL authors and three Git and Node authors
each produced six correct results. The [judge's findings and submissions](../../experiments/sql-operator/RESULTS.md)
include every observation. The supplied source, explicit instructions and
small sample limit the conclusion. No speed or preference claim follows
from this tie. The later Git fix has no score in this trial.

## Validation and limits

The final CLI passed 173 binary tests, 24 SQL integration tests, 16 portal
fixture expectations and six checkout probes. Both SQL scorecards passed
in a live standard with zero HTTP reads. The local registry smoke function
accepted the two expected statuses, rejected a broken executable and
skipped 0.21.0. Published packages still need the registry jobs on their
target platforms.

All 13 steps of `scripts/m3-acceptance.sh` passed with temporary PostgreSQL
and OpenFGA instances. Both replicas enforced a membership change in 2.66
seconds against a 60 second limit. The local notification tests covered
muting, redirects, retries, slow receivers and shutdown. The MCP suite
passed 18 tests. Its consumer check recorded 42 observations. All 23
example portal registrations passed after rebuilding the missing
connectors. Clippy passed on all CLI targets with warnings denied.

The first repository comparison reported 22 regressions. Rebuilding
`seikika-facts` brought in the new decision record format from main.
I split SQL planning, cache validation, local assessment rows and result
checks into helpers. I moved entry point handling out of the local command
dispatcher and used the existing portal task in CI. The next comparison
reported one remaining regression. I added the missing status line to the
rollout guide.

The final generated-file check passed, including the baseline comparison.
I ran the MCP and CLI consumer checks separately because the script used
the prebuilt binaries. The generated baseline adds eight entries with
no new failures. The SQL command reached silver, the top operator CLI
level. The task and operator study reached gold. The portable
`mise run test:sql` uses Node builtins to run the checkout binaries and
check JSON without a shell pipeline. The study grader also uses Node so
it can run the submissions under the same runtime. Neither added a package.
I checked the task against 15 simulated errors, including a missing or
false value for each of the six probes.

The [two-child test](../../examples/cloudflare-containers/sql-staging/test.mjs)
passed against the existing staging Workers. The full identity saw five
subjects and the reader saw two. Four HTTP reads produced the seven
expected rows. Replay matched with no HTTP. An incorrect second grant
gave 401 and no output rows. This exercises the new client against the
[previous server build](2026-12-31-sql-staging.md). The Workers use
fixed visibility lists.

The [rollout assessment](../../.seikika/sql/assessments/sql-rollout/sql/engine.yaml)
keeps capacity open. Rebuild and measure the release image before rollout.
Repeat the paired SQLite comparison, cold starts and sustained checks with
the intended workers, limits and grants. Keep enforcement disabled until
the evidence matches the target deployment.

## Replay the published revisions

The published history uses a GitHub noreply address. I checked that each
published commit has the same Git tree as the corresponding local revision.
Use the right column to replay the original measurements and reviews.

| Recorded locally | Published revision |
| --- | --- |
| `d0ca13b0` | `30955b48` |
| `96419a66` | `28807b8f` |
| `189d6927` | `b2570302` |
| `511900db` | `1ada2dc1` |
| `0704b535` | `74214734` |
| `2d09c981` | `e5138a56` |
| `e2b80a81` | `5bec0333` |
| `9252c2b5` | `8071acac` |
