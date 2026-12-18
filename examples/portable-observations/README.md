# Score existing LCOV and Ruff results

A report can score both measurements for `app.py` without starting either tool.
The [portal](seikika.yaml) joins two records on one file. The
[controller](prepare.py) reads a line report and a diagnostic report, checks
them against a fixed inventory and writes two observations and a plan.
See the [evidence contract design](../../docs/design/evidence-contract.md)
for the trust boundary.

With Python 3.11+ and a `seikika` CLI supporting `--observations` on PATH,
run this from the checkout root.

```sh
python3 -B examples/portable-observations/smoke.py
```

The five tests should pass. A missed line and a lint finding fail separate
rules. Failed scans and missing lines stop preparation. Stale coverage, a
different revision, a wrong pin, and changed or missing packets stop reporting
with exit 2 and no report. Successful reporting alone says nothing about
which rules passed.

## Follow the handoff

Start in `examples/portable-observations`. In this rehearsal one shell plays
both roles. The [LCOV](coverage.lcov.txt) and [SARIF](ruff.sarif) fixtures
come from coverage.py 7.18.0 and Ruff 0.14.0 on a synthetic four-line
`app.py` that defines and calls a doubling function. Only the rehearsal
assigns simulated measurement times to these fixtures.

Run the first block as the trusted controller. It prints the SHA-256 of the
exact plan bytes into the shell variable `pin`.

```sh
work=$(mktemp -d)
now=$(date +%s)
pin=$(python3 -B prepare.py . "$work/export" \
  --revision demo --attempt "demo-$now" \
  --coverage-time "$((now - 30))" --coverage-exit 0 \
  --ruff-time "$now" --ruff-exit 0 --ruff-target app.py)
```

Give the reader the export directory. In CI, deliver the authorized pin and
expected revision through a protected channel independent of the files.
Use a trusted copy of the portal. Never compute the expected pin from a
download or run scripts supplied with it.

```sh
seikika report . -o json --skip seikika,seikika-assessments \
  --observations "$work/export/plan.json" --observations-sha256 "$pin" \
  --observation-state tree:demo --collection require-existing
```

Expect two `reused` events on stderr. In stdout,
`scores.quality["file:app.py"].rules` should contain
`{"clean":"pass","covered":"pass"}`. Repeating the command rechecks the
original times against the reader's clock and a one-hour limit.

## Adapt a trusted job

- Authenticate the job and its exact outputs before preparation. Bind the
  revision to all effective inputs, including tool configuration. Supply a
  unique attempt per run, original Unix seconds for each measurement and
  actual exit statuses from the job. A digest alone cannot authenticate CI.
- The adapter expects line-only coverage for `app.py` with executable lines
  1, 2 and 4. Require successful execution and export. Update the inventory
  independently when the source changes. This example ignores function
  coverage and rejects branch data.
- An empty Ruff result cannot identify what ran. Require independent job
  evidence that `ruff check --isolated --no-cache --output-format sarif app.py`
  completed in `/build` for that exact file. Exit 0 needs zero results.
  Exit 1 needs findings on the expected URI. Other statuses stop preparation.
- Keep the raw files private. The reader needs only the plan and its two
  digest-named JSON files. The example accepts a narrow export format and
  assumes trusted inputs. It supplies no transport, job authentication or
  protection against replay of an authorized pin within its freshness window.

## Replay a private federation

Use a source build whose `seikika report --help` lists `--capture-inputs`.
From the checkout root, run the [three-level rehearsal](federation.py)
with Python 3.11 or later.

```sh
python3 -B examples/portable-observations/federation.py
```

Expect one passing test. The company portal includes the payments team,
which reads a public gateway report from a command. The test captures
fixture records and a native tier, then moves only the manifests to a
second checkout. Replay rebuilds the service dependency and tier, reads
the captured gateway report and leaves the command’s call count at one.
A wrong state, an expired capture and changed bytes each stop replay
with exit 2 and no report.

Keep the capture private and outside all directories you publish or serve.
It contains a restricted field the public report omits. The test controls
both checkouts and uses the same CLI build.
Deliver the trusted digest, state and age limit independently across jobs.
The age limit bounds time since capture. Verify the age and completeness
of the original sources separately. Use the public observation format
above for independent producers.
