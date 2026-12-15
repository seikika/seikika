# Portfolio evidence kit

Every identified repository gets a Seikika portal. The portfolio operator measures each one
externally. No fork or upstream installation is needed. The parent uses
`federation.reportSources` to compose the public reports and evaluates separate member-scope
rules for projects. Its roster can name several repositories per project or reuse a repository
across projects. A project without a primary remains in the inventory.

## Rebuild either example

Use Seikika 0.12.1, its workspace connector, Python 3.12 and PyYAML 6.0.3. From a checkout
with those tools on PATH, choose a fresh output directory and run

```sh
python3 -B packages/portfolio/assemble.py examples/cncf-portfolio examples/apache-portfolio --out /tmp/guides --test
cd /tmp/guides/workspace
seikika validate .
seikika report . --skip seikika,seikika-assessments,seikika-languages -o web --out /tmp/recomposed
```

The skip list omits implicit self-inspection and assessment collectors. Neither supplies
a portfolio measurement. Only the workspace connector is needed for the two examples.

Open `/tmp/guides/index.html` or `/tmp/guides/apache/index.html`. Both use the report UI
embedded in your CLI. A release predating the comparison view can still compose the same
publications. Inspect `report.json` for native results, `evidence.json` for the dated collection
and its limitations, and `clauses/` for the portable requirements. The CLI records ingestion
time independently. Compare child digests and outcomes between builds.

## Read the federation

With the directory reader, start at **Overview**. A project can include several repositories.
One publication can contain several language records. A check counts results, so use its listed
population when comparing groups. A skipped check might lack evidence or be outside scope.
Confirm the reason before asking someone to change their project.

For the dated CNCF example, search for OpenFGA. Open the census project, then the primary
repository. A project-wide check can fail even when the primary passes. The project lists
exact catalog title matches in its fields to help you inspect the other members. This is a
navigation aid. Only the published project check decides its result.

Choose **Checks**, then **Expose a test command per project language**. Select a language and **Not evaluated**.
Open a record and inspect its source references. A recipe can be declared without evidence
that it ran. Use **Share** to show the link, including your filters. A recipient needs the
same snapshot. Advanced tools retain the operator layout.

Maintainers can run the two sample journeys at three screen widths from the repository
root after building both web exports with this reader and installing Chromium for Playwright.

```sh
node npm/report-ui/scripts/portfolio.mjs /tmp/guides /tmp/guides/apache
```

In these profiles the repository Go check is published for each primary repository,
including those with no Go measurement. The language check counts one record per
detected language on a primary. Select **go** there for the language comparison.
Each group includes skipped observations in its denominator.

Version 0.2.1 of the Go and language packages names the two populations in the check
titles. The kit groups attributed review notes by practice in the existing support list.
Use the structured observations and reviews in `evidence.json` for automation. Treat
support prose as display text. The clause editions and rule identities are unchanged.
A publication's digest covers presentation too. Rebuild and inspect a new digest
before approving a producer transfer. Existing approved files stay pinned.

## Replace one producer

The [repository package](practices/README.md) describes the JSON adapter and a Git install.
The builder vendors four versioned packages. Each leaf can run from its own directory
under `workspace/repositories/` with the shared vendored packages. Find the source path
in `workspace/seikika.yaml`. Run `seikika report . --skip seikika,seikika-assessments,seikika-languages -o web --out /tmp/leaf` in the leaf.
For full regeneration use the builder. It publishes the public repository and language rows,
scores and definitions, leaving out repeated model metadata and actions. The parent verifies
the digest and content returned by Seikika. The scope adapter derives project-wide evidence
from these same repository observations and cross-checks the original roster. Rebuild the
scope data when the observations change. Re-running the parent alone reads the staged facts.

## Transfer one repository at the same revision

Start with a known external observation. The producer gets a self-contained portal with
the same packages, repository ID, scoped checks and public JSON inputs. It can run outside
the operator's checkout. The operator accepts a **report**, never the producer's code.

In a fresh directory, use the CNCF kit built above. This is an exercise with a fictional
owner. Do not publish it as an upstream endorsement.

```sh
base=/tmp/guides
(cd "$base" && sha256sum -c practice-kit.sha256)
python3 -m zipfile -e "$base/practice-kit.zip" operator
python3 operator/adopt.py export "$base/workspace" openfga/openfga producer --owner group:example
(cd producer && seikika validate . && seikika report . --skip seikika,seikika-assessments,seikika-languages -o web --out ../independent)
mkdir received
pin=$(python3 operator/adopt.py publish producer received)
sha256sum "$pin"
```

**Stop for review.** Inspect the report, its public fields, owner group and source revision.
Confirm control of the repository and the digest through a trusted channel such as a reviewed
change from its maintainers. The filename checks bytes only. It cannot authenticate a person.
The first publication replays operator measurements. Its issuer takes responsibility for
publication, without claiming to have independently collected or executed those checks.

In the exercise, copy the reviewed file into the operator profile. In a real portfolio, review
that addition in the profile's own version control. Keep the prior kit and its trusted digest.

```sh
mkdir -p operator/adoptions
cp "$pin" operator/adoptions/
python3 -B operator/build.py active
python3 -B operator/test_portal.py active
```

Look up the repository in `active/workspace/seikika.yaml`. The same logical source key now
points to `adoptions/<sha256>.json` and identifies the new group. The published portal ID,
owner and artifact digest change. The former operator publication remains under
`workspace/repositories/` outside the active federation. The project and language IDs, history,
scope, definitions, evidence and results stay fixed. Never count both publishers.

To roll back just this transfer, remove that pin from the active profile in review and rebuild.
For this one-repository exercise run

```sh
mv operator/adoptions archived
python3 -B operator/build.py rollback
cmp "$base/practice-kit.zip" rollback/practice-kit.zip
cmp "$base/evidence.json" rollback/evidence.json
```

**Boundary.** This is a parity check for primary repositories with GitHub IDs. Each rebuild
still generates an operator copy. Replace the pin when inputs, decisions or the reader's
publication format change. A mismatch stops the build. Retain the last reviewed edition
while resolving it. Make policy changes separately so the effect of a transfer is observable.
The kit does not provide ongoing synchronization, authentication or independent measurement.

## External portals

An operator can supply `external.yaml` and `receipts.json` beside a profile's inputs.
See the CNCF profile for working OpenFGA and youki examples. Each definition names the
repository, immutable GitHub ID, one file, trimmed lines to look for, and ordinary Seikika
Repository scorecards. Names must begin with `external-`. The adapter never merges an
arbitrary connector, action, include or manifest from the observed repository.

An exact line match supplies a signal and a revision-specific citation. A missing line can
disprove that narrow textual requirement only. It cannot establish that the practice is absent.
An identity mismatch, stale receipt or changed definition stops the build. To collect from
public GitHub after reviewing changes, run from this directory with the profile path set

```sh
python3 -m practices.collectors.external "$PROFILE" > /tmp/receipts.json
cp /tmp/receipts.json "$PROFILE/receipts.json"
```

Inspect new receipts before publishing. The definition, revision and file digests allow a
reviewer to repeat collection. Saved matches are operator claims. Never mix them into the
shared detector's accuracy measurements.

## Replay and inspect

Verify the exported ZIP with `sha256sum -c practice-kit.sha256` against a trusted checksum.
Extract it into a fresh directory and run `python3 -B build.py /tmp/replay` there. The kit
includes the OpenClauseSpec reference reader, license, collectors, packages and public inputs.
A profile contributes only reviewed configuration and data. The collectors run separately from
the native workspace connector. To adopt a new roster start with the Apache example.

## Languages and history

Inspect the language subject's tool guide, source traces, attributed support and earlier
direct observations. A root manifest can represent build tooling. Direct and delegated
commands answer different questions.

The two language standards qualify a discoverable test or analysis command. The adapter checks
root Make and literal Just recipes, tox test environment commands, package scripts,
workflow commands and three named actions. Type checks count as analysis for Python and
JavaScript. Compilation alone is insufficient. Just and tox contribute to the current
snapshot only because the older file inventories omit them. It follows literal
local includes, Makefile redirects, scripts and local action references to a depth of three with a
32-file budget per project. It shows one shortest matching chain. It cannot resolve arbitrary shell
variables, external workflows or conditional execution. Matching a package script does not prove it
runs tests effectively. Unobserved commands stay unknown. Inspect `languages.py` for the exact rules.

GitHub check runs and step conclusions are independent evidence. The extended collector requests up
to 40 contexts, each with up to 40 steps. Only normalized categories, outcomes, step numbers and links
for the same project and revision are retained. A user-defined label may be misleading. A skipped
step inside a successful job is still skipped. Inspect the logs before attributing an outcome to a
tool. Raw source caches are private. Keep them outside the checkout and delete them after review.

The historical sample uses the latest reachable commit returned by GitHub at each of three UTC cutoffs,
90 days apart. A revision can repeat. Samples describe source as reconstructed from today's graph.
They cannot recover deleted history or prove which default branch was active in the past. Compare
only projects with the selected marker at all four dates. Direct scans use identical detectors at
every date. A disappearing command may have moved. The adapter never reconstructs CI results or
branch protection from old code.

## Evidence and correction contract

The project-level direct Go checks and the linked language checks have different scopes.
Read the clause and its edition before comparing results. Language support is exported in the
native ProjectLanguage fields and downloadable report. A matching step label does not certify the
command that ran. CI status, enforcement and effectiveness remain independent.

The CNCF example shows five reviewed declarations that the scanner missed. The source verdict stays unknown. A trusted operator can add an optional `reviews.json` array to a profile. Each entry identifies a
GitHub database `id`, `sha`, `language`, `practice` (testing or analysis), exact clause SHA-256
`edition`, `level` (declared, executed, enforced or effective), `reviewer`, ISO `date`, `basis` and
HTTPS `url`. Executions require a result of success, failure or cancelled. Effectiveness requires a
metric, window and result. Include only information approved for publication. These are attributed
reviews, not independent verification. They cannot raise a source verdict. Conflicting or stale reviews
block publication. Correct the source or submit a new dated observation and rebuild.

## Record actual policy changes

`python3 timeline.py record` archives the checked input once. Run `python3 timeline.py sample --days 7`
from a daily operator job to add GitHub policy measurements when due. This is opt-in and uses the
same reviewed roster and REST quota as refresh.py. Run from a trusted checkout. Each UTC day is
immutable. Overlapping invocations cannot replace a different record. No host scheduler is enabled
by the example. Keep the archive with the operator checkout and rebuild to expose new dates.

The archive retains repository IDs, head revisions, measured facts and a digest of the active member
set. The builder replays them under the current clause editions in `evidence.json`. Member changes suppress the
corresponding comparisons. Lightweight samples do not measure language commands and keep those
values unknown. Failed collection attempts produce redacted receipts under `snapshots/failed`. No partial pass is recorded. The first snapshot alone establishes no policy trend. Use a fresh directory for a
different roster or collection on the same day.

## Collect another observation

Keep `inputs.json` immutable as the prior baseline. Review the roster, IDs, aliases and memberships
against the registries before each run. Update those inputs explicitly when the cohort changes.
With a read-only GitHub CLI login, available quota and a new cache directory, run from an extracted kit. For a new roster, omit --previous and use a fresh snapshots directory.

```sh
cp inputs.json prior.json  # use roster.json as the refresh input for a new consumer
python3 -m practices.collectors.refresh prior.json inventory.json
python3 -m practices.collectors.collect inventory.json ./dated-cache next.json --fetch
python3 -m practices.collectors.evidence next.json ./dated-cache next-signals.json --fetch
cp next.json inputs.json
cp next-signals.json signals.json
if test -f external.yaml; then
  python3 -m practices.collectors.external . > next-receipts.json && mv next-receipts.json receipts.json || exit 1
fi
python3 timeline.py record
python3 build.py /tmp/next-guide --previous prior.json
```

Budget about 1,700 GitHub REST reads plus batched GraphQL and two additional requests per external source for identity and content.
Use UTC. The roster stays fixed until reviewed. The inventory refresh drops auxiliary initial file hints.
A failed request can require a new collection. Keep the cache private and outside version control.
Unchanged, dated caches can be reimported without `--fetch`. Missing external pages and unverified
joins never substitute yesterday's grades. A changed member set is labeled in the comparison.
The kit includes current inputs and dated policy projections. Retain any optional full prior input separately.
