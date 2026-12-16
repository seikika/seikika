# Compare the same capability across runners

Run from a checkout with a freshly built Seikika CLI, its runner connector and rustfmt on PATH. Install the repository’s CI Python requirements for JSON Schema validation.

```sh
export PATH="$PWD/target/debug:$PATH" SEIKIKA_CONNECTORS_DIR="$PWD/target/debug"
# With rustup, carry this checkout's toolchain into the temporary repository.
export RUSTUP_TOOLCHAIN="$(rustup show active-toolchain | cut -d' ' -f1)"
python3 experiments/capability-coverage/rehearse.py --out /tmp/team-coverage
```

The script creates a fresh Git consumer, vendors the package, commits its files and writes revision-bound portable outcomes. Open `/tmp/team-coverage/web/index.html` for the partial run. In the Team capability coverage card, expand the API team's `coverage:api/lint` rule. The evidence lists Ruff's contribution and the missing file. The same directory contains full and partial agent reports, the portal score snapshot, and the bundle used for the web report.

| Team | Evidence under test | Full evaluation |
| --- | --- | --- |
| api | Normalized fixture from the captured Qlty 0.676.0 and Ruff 0.14.6 run | 2/2, including ruff:F401 |
| infra | Normalized fixture from the MegaLinter v10.2.0 JSONReporter serialization | 2/2 |
| web | Modeled Trunk/ESLint receipt | 1/1 |
| ops | Modeled Super-Linter/Ruff receipt | 2/2 |
| custom | Three overlapping bespoke receipts | 2/2, with contributions of 1, 2 and 1 |
| sdk | Live rustfmt check on the committed Rust fixture | 1/1 |

**Acceptance criteria.** The Qlty patch capture leaves dirty.py missing at 1/2. Replacing Qlty with a complete pre-commit receipt preserves the file totals. Removing its evidence leaves the obligation visible at 0/2. In the target-only receipt, clean.py stays targeted and only the file with the observed finding counts. The package's score and human report must show the same partial result as the command.

The archived native fixtures retain the identity, target and outcome fields from the real producer. Environment, private paths and shell commands were removed. The [provider study](../../docs/audits/meta-linter-interoperability.md) records the native Qlty, pre-commit and reviewdog runs. Trunk and Super-Linter use the generic CI contract. The MegaLinter fixture was serialized by the tagged reporter with jsonpickle 4.1.1 from two controlled successful file results. This exercises the real JSON encoding; the full MegaLinter container was not run. See the pinned [reporter](https://github.com/oxsecurity/megalinter/blob/v10.2.0/megalinter/reporters/JsonReporter.py) and [linter](https://github.com/oxsecurity/megalinter/blob/v10.2.0/megalinter/Linter.py).

## Replay the same six observations

The rehearsal calls `seikika connector records` once for the patch case. It splits
the resulting snapshot into five lint records in `ci/lint.json` and one format
record in `ci/format.json`. The [evidence plan](../../docs/design/evidence-admission.md)
in `ci/plan.json` takes the six expected IDs from the policy. Its subject combines
the fixture revision and the digest of the input bundle.

The script moves the bundle out of reach while two independent reports consume the
same pinned plan. It checks that the scores and evidence metadata agree. To see the
six reused records in the acquisition trace, run this within an hour of collection.

```sh
(
  cd /tmp/team-coverage
  export SEIKIKA_EVIDENCE_TRACE=1
  export SEIKIKA_EVIDENCE_SHA256="$(python3 -c 'import json; print(json.load(open("scores.json"))["evidence"]["planSha256"])')"
  seikika report .seikika --skip seikika,seikika-assessments \
    --evidence-plan ci/plan.json -o json --out replayed.json
)
```

The two skipped connectors are outside this exercise. The local fixture controls
both the plan and the saved score snapshot. In CI pass the trusted plan digest
separately from the downloaded files.

The API team's missing file is a valid observation and fails its rule. A missing
team invalidates the entire batch. The script restores the live bundle and tries
`ci/incomplete.json` without the format part. The original pin rejects the changed
plan. Even with a new matching pin, the CLI reports five of six subjects, exits 2
and writes no report.

## Check this repository

In a clean checkout at the revision being evaluated, install its pinned Node dependencies and Ruff. Run the same commands as CI.

```sh
python3 experiments/capability-coverage/repo-checks.py /tmp/language-coverage.json
seikika tools coverage runs --evidence /tmp/language-coverage.json --fail-on-gap
```

Stylelint and npm-package-json-lint supply native result rows from the existing language checks. The package's Ruff receipt helper uses Ruff's own file selection. Their scopes are independently declared in `.seikika/capabilities.json`. Repository lint findings still fail the producer step. For a control, remove one subject from a copy of the evidence. The coverage gate should print that exact file and exit 1.

The native hook trial runs the published package against real pre-commit and Ruff. With pre-commit 4.7.0 and Ruff 0.14.0 on PATH, run `python3 experiments/capability-coverage/hook_trial.py`. A finding in dirty.py is preserved. A file excluded by Ruff remains missing, even though pre-commit passed it to the hook. The full and patch runs yield 2/3 and 1/3.

On Seikika's maintained tree, removing just the receipt for `sites/good-standard-bad-standard/src/styles/site.css` changed stylesheet coverage from 10/10 to 9/10. Manifest coverage stayed at 14/14 and Python stayed at 73/73. The CLI exited 1 and printed the omitted path.

## Super-Linter adoption on GRASS

OSGeo/GRASS already enables `VALIDATE_BASH_EXEC` in its pinned [Super-Linter workflow](https://github.com/OSGeo/grass/blob/a810516dcb003c6258e08c92356cb576f57b1818/.github/workflows/super-linter.yml#L37).
We ran the v9.0.0 slim image's original entrypoint and environment locally, selecting
its existing executable-script lane and the nine committed `.github/workflows/*.sh` files.
The coverage policy independently required those nine paths. No changes went to GRASS.

To repeat with Docker, Python, the built Seikika CLI and a checkout of this repository,
save its path in `SEIKIKA_ROOT`, then run:

```sh
git clone https://github.com/OSGeo/grass.git grass-trial
cd grass-trial
git checkout --detach a810516dcb003c6258e08c92356cb576f57b1818
printf '%s\n' '{"format":"seikika-capabilities/v1","requirements":[{"team":"ops","capability":"executable","files":[".github/workflows/*.sh"]}]}' > policy.json
test ! -e super-linter-output
docker run --rm -v "$PWD:/tmp/lint" -e RUN_LOCAL=true -e DEFAULT_WORKSPACE=/tmp/lint \
  -e DEFAULT_BRANCH=main -e VALIDATE_ALL_CODEBASE=true -e VALIDATE_BASH_EXEC=true \
  -e LINTER_RULES_PATH=. -e 'FILTER_REGEX_INCLUDE=^.*\.github/workflows/[^/]+\.sh$' \
  -e SAVE_SUPER_LINTER_OUTPUT=true ghcr.io/super-linter/super-linter:slim-v9.0.0
python3 "$SEIKIKA_ROOT/packages/capability-coverage/super_linter_receipt.py" \
  super-linter-output/super-linter --workspace /tmp/lint --revision "$(git rev-parse HEAD)" \
  --provider-version 9.0.0 --team ops --capability executable --scope explicit > evidence.json
"$SEIKIKA_ROOT/target/debug/seikika" tools coverage runs --policy policy.json \
  --evidence evidence.json --format json --fail-on-gap
```

All nine native worker records matched the selected-file roster. The report credited nine
files to `super-linter / bash-exec`. On a disposable commit we removed the executable bit
from `print_versions.sh`, added a shell library without a shebang, enabled
`BASH_EXEC_IGNORE_LIBRARIES` and excluded `test_thorough.sh` only in the runner. The
native job exited 1. Coverage credited eight of ten files, including the permission finding,
and named both the ignored library and omitted script. Reusing the original receipt on
the control commit exited 2.

| Measurement on one Linux host | Observed |
|---|---|
| Original entrypoint with receipt retention disabled, seconds | 36.806, 30.319, 28.233 |
| Original entrypoint with receipt retention enabled, seconds | 59.632, 35.508, 33.733 |
| Import and CLI report, seven replays with only Git on the executable search path | Median 43 ms import and 32 ms report, zero engine invocations |
| Fresh shallow fetch through first 9/9 report with the CLI and container ready | 49.6 s total: 12.0 s checkout and policy, 37.5 s runner, 0.11 s receipt and report |
| Saved native output, including the runner's file-selection records | 1.1 MiB |

The median retained run took 5.2 seconds longer on this host. The spread includes
filesystem warm-up and concurrent work. The worker always produces the records internally.
Saving them also moves its output directory onto the mounted checkout. Image download,
development tool installation and container startup are outside these entrypoint timings.
The local Docker storage driver required flattening the image filesystem before the run.
