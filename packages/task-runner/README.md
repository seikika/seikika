# Task runner standard

[Inspect the tasks exposed by a project](https://seikika.com/packages/task-runner/).

This package is a tool in the box ([seikika-and-tools.md](../../docs/design/seikika-and-tools.md)):
`list-tasks.py` asks each runner for its own task listing and prints NDJSON records for the
`builtin:runner` connector. Taken out of the box, it is the same command with the same output.
It doesn't run tasks, and it doesn't replace the runner's validation: it reports the runner's
own `mise tasks validate` errors.

| Runner | Listing | Also read |
| --- | --- | --- |
| mise 2026.11.14 or later | `mise tasks ls --json --hidden`, `mise tasks validate --json` | `mise.toml`, for `run_windows` and `confirm`, which the listing leaves out |
| just | `just --dump --dump-format json` | `justfile`, for `[windows]` recipes, which the dump leaves out |
| Task | `task --list-all --json` | `Taskfile.yml`, for command bodies |
| npm, pnpm, Yarn, Bun | none | `package.json` `scripts` |

It also reads the workflows that check pull requests, and the local composite actions they use, for
check commands that have no task. Post-merge workflows (`pull_request: {types: [closed]}`), jobs
and steps whose `if:` requires another event, steps in a directory outside the checkout (a consumer
repository a job sets up), scripts run from a second checkout at another commit, and lines inside a
quoted argument (a script passed to a container) are left out: no contributor runs them before
pushing, or this checkout's runner cannot list them. It reads the agent instruction files for
`mise run`, `just` and `task` calls to tasks that don't exist. The rules and what each runner's docs say behind them are in
[task-runner-standards.md](../../docs/design/task-runner-standards.md), and the choice of mise for
this repository is D01M94XJB5Q7H95Y1S8HVWW5G2P.

## Use it

It needs Python 3 with PyYAML, Git, and each runner the repository uses on `PATH`. Seikika runs
the adapter from the package's own directory, so there is nothing to copy. List each SDLC stage
that must have a task tagged `seikika:LAYER:STAGE` under `stages`:

```yaml
include:
  - package: github:seikika/seikika/packages/task-runner@<revision>
    with:
      stages: [maintainer:test, operator:validate]
```

Every parameter is optional. `root` (default `.`) is the checkout to read, relative to where
Seikika runs. To see the records, run the adapter alone from your checkout, with SEIKIKA set to
a clone of the Seikika source at the pinned revision:
`python3 "$SEIKIKA/packages/task-runner/list-tasks.py" . --stage operator:validate`.

The public guide is [Task runner standards](../../npm/site/src/content/docs/packages/task-runner.md).

## Limits and compatibility

- The listing needs each runner the repository uses. If one is missing, the adapter exits with
  `mise is not on PATH` (or the runner's name), the job produces no records, and nothing is scored
  until the runner is installed: a missing runner never reads as a pass. `seikika doctor` runs
  the job's `check` (`list-tasks.py --check`), which names a missing runner or PyYAML before a
  report does.
- Workflow and agent-doc commands are read as text. A check run inside a script, or inside an
  action from another repository, is not seen; local composite actions are read.
- The public surface is the parameters above, the two scorecards and their rule names, the `Task`
  and `TaskRunner` fields, and the record shape. A renamed parameter keeps working, marked
  `deprecated:` with its replacement, until the next major version. It needs a Seikika that
  substitutes the package directory token in fragments
  ([packages.md](../../docs/design/packages.md) §3, D01M95S4SCV0HFGRSW0WHZT89F4).

## Test it

```sh
python3 packages/task-runner/tests/test_list_tasks.py
seikika test packages/task-runner/tests
```

`tests/fixtures/task-runner.ndjson` is the adapter's output for `tests/repository`, recorded with
mise 2026.11.14, just 1.59.0 and Task 3.55.0. After changing `tests/repository`, regenerate it with
`python3 packages/task-runner/list-tasks.py packages/task-runner/tests/repository --stage
maintainer:test --stage operator:validate --stage operator:monitor --stage operator:plan` and review
the diff. The Seikika-for-Seikika portal replays
the same records as `.seikika/fixtures/maintainer-task-runner.ndjson`; copy the file there too.

## Trace checks before enrolling them

Start with a trusted copy of this package, Python 3.11 or later and PyYAML.
Run the reader against a checkout without running any of its tasks.

```sh
python3 -IB packages/task-runner/discover.py .
```

Read `routes` for each caller, its location, task chain, source files and
terminal check. The summary intersects named terminal tasks reached from GitHub
Actions and agent instructions. A direct call bypasses a named task. A missing
name is broken. Cycles and unsupported commands can return unknown. Look at
unknowns even when another path reaches the tool.

This reader follows root package scripts and simple mise runs and dependencies.
It reads workflow run steps and inline commands in root agent guides. A mention
can be an example. Conditions, shell state, delegated workflows, nested projects
and generated commands require review. A shared name proves neither equal
arguments nor execution. The reader cannot establish that CI protects a branch.
Use `--checks FILE` to supply a different [command vocabulary](checks.json).
A new practice can use command prefixes and excluded arguments without a CLI change.

When the route stops at a wrapper, inspect the exact invocation and source.
Prefer exposing the check as a named task that both callers use. If that is
impractical, ask a reviewer to cite the wrapper line and explain the arguments
and conditions. Leave uncertain cases unknown. For an unconditional call in
`custom.js`, pass a reviewed JSON array with `--bindings FILE`. Replace the
digest with the output of `sha256sum custom.js`.

```json
[{"source":"custom.js","argv":["node","custom.js"],"invokes":["tsc","--noEmit"],"sha256":"REPLACE_WITH_DIGEST"}]
```

The invocation must match exactly. The reader marks the route reviewed and
rejects a changed wrapper. The digest covers only that file. Review imported
code and environmental assumptions separately. Keep annotations under review
alongside the consumer. See the [paired experiment](../../experiments/task-inference/RESULTS.md).

## Ratchet adoption in a trusted checkout

The optional [fragment](adoption.yaml) adds three scorecards. The default
package stays unchanged. Copy the [example portal](../../.seikika/adoption/seikika.yaml)
and adapt its runner jobs, project, ESLint flat config and explicit file list.
The consumer owns enrollment and its baseline. These jobs run project code.
Use a trusted checkout with installed dependencies, a built CLI and runner,
and a populated Cargo cache with Clippy installed.

- Maintainers share a named check across CI and instructions to avoid drift.
  Inspect the route evidence and remove duplicate direct commands.
- For each enrolled script, ESLint must select the file and enable a rule.
  Then improve compiler membership and diagnostics before converting the file.
  The adapter reads one TypeScript project and respects per-file checking directives.
  It rejects project references. Review renames as enrollment changes.
- Each root workspace package should have a clean all-targets Clippy run.
  The adapter uses locked offline dependencies and requires completed artifacts.
  Review warning codes per package. This tracks clean packages under the current
  lint settings. It does not count repeated warnings or enforce every feature set.

In this repository run the following commands. Review the report before updating
the baseline and inspect the resulting diff. Retain existing subjects unless the
owner has reviewed a removal. To add coverage, enroll another source in the portal
and the corresponding native tasks.

```sh
mise run test:task-runner
mise run check:adoption
target/debug/seikika report .seikika/adoption --baseline .seikika/adoption/results.json --update
```

## Review a shared task

A shared task name still earns routing credit when the workflow runs only on
request. To decide whether CI is adequate, include [review.yaml](review.yaml)
in a separate advisory portal. Use the [maintainer example](../../.seikika/adequacy/seikika.yaml)
from a Git checkout. Set the runner command and watched paths for your project.
The consumer owns the scope, the merge policy and each judgment.

Run the static reader separately with Python 3.11+ and PyYAML.

```sh
python3 -B packages/task-runner/review.py . --full
```

The reader joins existing discovery routes to GitHub job and step declarations.
Lint reports cannot link a contributor instruction to a trigger. The reader
reuses the task adapter's PR event filter. It never runs the inspected tasks.
A declaration cannot prove that CI ran. Inspect expressions, wrappers, filters,
checkout paths and required checks. Leads are word matches, including false
positives. Unresolved calls and delegated actions are shared across practices.
The brief samples five locations per list. Use the full output for investigation.

Use `--watch=lint=path` to include file contents in the lint review fingerprint
and `--members=lint=src/*.js` to track names alone. Quote globs in the shell.
The special subject `all` shares a watch. With `--system`, the system review
depends on all practice fingerprints. To use reviewed wrappers, pass
`--bindings=hints.json` relative to the consumer root. Supply the same bindings
to discovery. A changed wrapper needs a new review.

For automatic enrollment in the JavaScript adapter, replace the explicit file
list after the two configs with `--modules scripts`. This selects immediate
`.mjs` and `.mts` children except `.d.mts`. Keep explicit inputs for other scopes.

For a strict cohort, put `--require-strict` before the list or `--modules`.
This requires the project to enable strict mode without disabling individual
strict flags. The adapter uses the option declarations in TypeScript 5.9.
Check that interface before upgrading. A compiler without those declarations
cannot supply this evidence. The flag leaves enrollment under project control.

### Limit repeat reviews

Select these options in the runner command. They leave ordinary file watches
in place. Remove a whole-file watch when a narrower option replaces it.

* `--adoption-baseline=.seikika/adoption/results.json` reads the
  [adoption scorecards](adoption.yaml) from a version 1 report for the
  `adoption` portal. The shared script level combines two checks. The reader
  separates failures and diagnostic keys by rule. Both reviews track script
  membership. A new rule, an unexplained level or evidence without a
  matching failure restores the whole-file watch for all three practices.
  A missing file, invalid JSON or a duplicate key stops the reader. Watch
  the policy files separately.
* `--exclude-member=scripts/*.d.mts` omits declaration files from the name
  lists. Content watches still apply. Use this with the module scope above.
* With `--system`, pass `--judgments=assessments/ci-adequacy/practice/*.yaml`
  relative to the checkout. The system review tracks each file and its
  judgment. It ignores the four top-level fields that `assess refresh`
  updates (`subjectHash`, `rubricHash`, `at` and `contributors`). A YAML alias
  restores the whole-file watch for that assessment. Keep running
  `assess check` to validate records and citations.

For example, admitting a script that already passes ESLint to the strict
project changes the type review and the system review. Removing that script
from the inventory also changes the lint review. A shared workflow edit can
still affect every practice.

### Calibrate the reviewer

Copy the [six practice cases](../../.seikika/adequacy/calibration/ci-adequacy)
to `calibration/ci-adequacy` in your portal. Use fresh readers for your runs.
Give them only the brief. Save each answer under `runs/` with the assessor,
configuration, date and rubric hash. Keep the expected answers out of the brief.

```sh
target/debug/seikika assess calibrate .seikika/adequacy --rubric ci-adequacy --brief
target/debug/seikika assess calibrate .seikika/adequacy --rubric ci-adequacy
```

Two independent sessions with the same model and configuration matched all
19 keyed judgments each. Both flagged an ambiguity in the ferry case.
A manual job misses a required automatic trigger. A merge rule could still
require a manual result. Leave enforcement unsure until you inspect the rule
and execution. In quarry, a clear local recipe remains actionable even when
a narrower CI command lets a defect through. Judge the escape separately.

These are synthetic cases. Agreement tests interpretation on these examples.
It cannot establish that a reviewer will find an omitted obligation in a real
project. Challenge the next disputed judgment with a new case and a control.

## Inventory a checkout before adopting checks

Run the trusted package from this repository with Python 3.11 and PyYAML.
Pass a source checkout as the last argument. The reader treats tasks and
workflows as text and runs no commands from that checkout.

```sh
python3 -IB packages/task-runner/inventory.py .
python3 -IB packages/task-runner/inventory.py --json /path/to/checkout
```

Start with the table. For a missing or unexpected check, inspect the JSON
route, caller, definition files and trigger context. A shared task can still
receive different flags. Delegations, shell expansion and inherited settings
need review. A question mark means the reader has no confirmed evidence.
Use `--bindings` only for a reviewed wrapper with a matching source digest.
Use `--records` to supply practice records for adoption.yaml. Direct calls
remain separate from named tasks. Existing portals keep their current reader.

To try another check, copy [the declarations](declarations/) into a trusted
directory, add this file as go.json and pass the directory to
`--declarations`. That directory replaces the defaults.

```json
{
  "version": 1, "name": "go", "kind": "practice", "practice": "formatting",
  "commands": [["gofmt", "-l"]], "exclude": [],
  "limits": "Check whether the job fails when the formatter lists paths."
}
```

A practice declares command prefixes. Runners describe scripts, tasks and
aliases. The caller declaration lists workflows and guides. Conflicting
owners cause an error. A new file syntax requires a package reader.

For this checkout, join the saved adoption and enforcement evidence.

```sh
seikika assess check .seikika/adequacy -o json > /tmp/adequacy.json
python3 -IB packages/task-runner/inventory.py . \
  --baseline .seikika/adoption/results.json --assessments /tmp/adequacy.json
```

Confirm that both snapshots belong to this checkout and revision. The JSON
includes input digests. A fresh assessment records a judgment at capture
time. Verify current runs and branch rules separately.

## Protect a family of files

A test runner can check every example it finds and stay green when the
last example disappears. A release owner can annotate the required family
once and let [roster.py](roster.py) discover its members on every build.
This optional Python 3.11+ command reads names, without executing project
code. It works for migration scripts and documentation samples too.

Start in an empty directory. Set PACKAGE to the absolute path of this
package. The release team owns the policy outside the candidate because
a disappearing file cannot carry the only copy of its own obligation.

```sh
mkdir -p candidate/examples/east
echo 'export {}' > candidate/examples/east/demo.cts
cat > policy.json <<'JSON'
{
  "version": "roster/v1",
  "families": {
    "commonjs": {
      "directory": "examples",
      "suffix": ".cts",
      "minimum": 1,
      "owner": "sdk",
      "why": "Keep a working CommonJS consumer in the distribution."
    }
  }
}
JSON
python3 -IB "$PACKAGE/roster.py" candidate policy.json --json
```

The directory is relative to the inspected root. Use simple ASCII
components beginning with a letter, digit or underscore and containing
only those characters, dots and hyphens. The reader walks subdirectories
and matches a literal case-sensitive filename suffix. It counts regular
file paths, including empty files. Families may overlap. Keep separate
compiler and content checks. A missing directory counts as zero.
A symlink within the selected tree makes the observation unavailable.
Run on an immutable, isolated copy. The reader offers no filesystem sandbox.

In direct CI omit `--json` for a summary. Both modes exit 0 for satisfied
obligations, 1 for a shortfall and 2 for invalid inputs. Restore a missing
file or move it back under the intended directory. A rename in scope
keeps the count. Compare `coverageHash` for each family to reconsider
membership when its names, policy or retirement change. Edits to contents
leave that hash unchanged. Never use it to skip compiler or trigger checks.

To retire the whole family, the owner reviews the reason and the
`revision` printed by `--json`. Supply a separate protected JSON object
with `--retirements decisions.json`. For example, substitute the actual
revision below. Keep the obligation in the policy while it is retired.

```json
{"commonjs":{"revision":"COPY_REVISION","owner":"sdk","reason":"Support ended after migration."}}
```

The reader requires zero remaining members, the declared owner and the
revision of this family. Changed obligations, stale records and live files
with a retirement stop the job. Protect both files, the job and checker
outside untrusted changes. Matching strings cannot authenticate a reviewer.

For a portal, include [roster.yaml](roster.yaml) with a runner named
`roster` declaring the `family` record kind. Run the same command with
`--records` and NDJSON parsing. This mode emits even short families and
leaves the decision to the membership scorecard. In a reviewed healthy
checkout create the baseline with `seikika report . --baseline good.json
--update`. Verify every family is covered. In CI run `seikika report .
--baseline good.json --ci --fail-on-unknown` against that protected baseline.
The runner must receive the same trusted policy as direct CI. Never
regenerate the baseline from an unreviewed candidate.
