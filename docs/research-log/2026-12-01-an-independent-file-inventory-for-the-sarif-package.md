---
date: 2026-12-01
pr: 280
commit: b6c5560b36
---

# An independent file inventory for the SARIF package

On Linux, the [consumer rehearsal](../../packages/sarif/tests/coverage.py) used Ruff 0.14.0 and a CLI built from `ae9230d6`. It vendored the candidate SARIF package into a disposable consumer with two enrolled files. An undefined name caused a lint regression with complete coverage. Restoring the code and narrowing the file selector instead produced `incomplete`, named `py-lint:jobs/nightly job.py`, and left the baseline byte-for-byte intact on `--update`. Restoring the selector passed strict CI. An unconfigured consumer passed without a roster. The checksum-verified v0.3.0 Linux CLI separately validated the candidate package with the option omitted and passed its four original fixture assertions.

The maintainer portal scored all 72 subjects enrolled by the [Git inventory](../../.seikika/maintained-python-inventory.py). These checks exercise a package consumer and this project's own policy. Independent team adoption remains open. [Operator instructions](../../packages/sarif/README.md#check-whether-every-enrolled-file-was-scored)

Replayed the public SARIF setup in a fresh consumer with an empty package cache, the released v0.4.0 Linux CLI and Runner, and Ruff 0.14.0. Installed the tagged include, installed again with the generated lock and `--frozen`, then ran validation, doctor and the report. The roster in the guide produced two scored subjects. Narrowing the selector to the app directory made CI exit 1 and name the missing job. The tagged fixture tests, HTML report and five-case coverage rehearsal also passed. [Tagged package](https://github.com/seikika/seikika/tree/v0.4.0/packages/sarif)
