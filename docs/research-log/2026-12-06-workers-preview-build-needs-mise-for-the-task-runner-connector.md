---
date: 2026-12-06
---

# Workers preview build needs mise for the task-runner connector


**Result:** Workers Builds failed on `main` from the #401 merge (`d29db53`), after passing on
`fae19ae`. `examples/cloudflare-containers/stage.sh` runs the Seikika-for-Seikika report outside
GitHub Actions. #401 added the `maintainer-task-runner` connector, which lists tasks with
`mise tasks ls`. Pages CI installs mise through `.github/actions/mise-tasks`, but `stage.sh` did
not. `scripts/ci-tools.sh mise` now installs the same pin, and both `stage.sh` and
`scripts/regen-site-report.sh` set the same environment variables as the action.

Open Code Review found a second gap. `stage.sh` runs the report in a fresh venv, and the
task-runner and package-contract adapters both import PyYAML, which pages CI installs from
`examples/reference-portal/tools/requirements.txt`. `scripts/requirements-report.txt` pins the
same `pyyaml==6.0.4`, hashed for CPython 3.11 to 3.14 and the sdist, because the Workers image's
Python version is not set by this repository; `tomllib` in task-runner needs 3.11 or later.
`stage.sh` installs it into its venv. `regen-site-report.sh` now does the same, in a venv beside
its tools, since a distro Python refuses `pip install` (PEP 668). It also passes
`tools install --via pip`. With mise on PATH, `--via auto` would choose mise, and
`MISE_OFFLINE=1 mise install pipx:zizmor@1.32.0` fails because mise has no Python of its own;
Open Code Review found this with a dry run.

The Cloudflare build log is on the dashboard, which this session can't read, so the cause was
reproduced locally instead.

| Run (tree of `main` at `910f6d6`) | Result |
|---|---|
| `seikika report .seikika --skip runner,github-actions --baseline .seikika/results.json` with no mise on PATH | exit 2: `connector maintainer-task-runner: … mise is not on PATH` |
| `bash scripts/ci-tools.sh DIR mise` | the tarball matched both the pinned SHA-256 and upstream's `SHASUMS256.txt` (`42a3ff51…`); `mise --version` printed 2026.11.14 |
| The same report with that mise, `MISE_OFFLINE=1`, `MISE_TASK_RUN_AUTO_INSTALL=false` and `MISE_TRUSTED_CONFIG_PATHS` set, and ruff 0.14.0 | exit 0, no regressions, but with the host `python3`, which has PyYAML |
| As `stage.sh` runs it: a fresh venv with `scripts/requirements-report.txt`, then `seikika tools install .seikika --via pip`, with the venv and mise first on PATH | exit 0, no regressions |

Bats, Scorecard and osv-scanner could not be fetched here (codeload answered 403), so that run
lacked them; the ratchet raised no regression for them. Under ruff 0.16.9 instead of the pin, the
same run reported 51 `maintainer-python` regressions, which is why the pin matters.
