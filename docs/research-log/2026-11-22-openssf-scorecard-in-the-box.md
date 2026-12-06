---
date: 2026-11-22
commit: 9c51976efb
---

# OpenSSF Scorecard in the box

**Context:** D01M82E93XAPNE0WFXEPJZ59WG4

Scorecard v5.7.0 from its release, SHA-256 `3b08ec0a…` matching `scorecard_checksums.txt`; `main` needs Go 1.27, and Go 1.24 is installed here. `--local .` on the working tree took 200 s and scored Binary-Artifacts 0, because it counted 3,462 untracked `__pycache__` and `node_modules` files. On an export of the tracked files it took 20 s and aggregated 7.2: ten 10s apart from License 9, Pinned-Dependencies 4, Security-Policy 4, Fuzzing 0 and Token-Permissions 0. `--format sarif` refuses without `ENABLE_SARIF`, and with it needs a policy file. `--format probe` gives 162 findings (94 False, 66 True). The runner's new `scorecard` fitting and `tracked` option, through `seikika connector records`, gave the same 11 checks in 25 s.
