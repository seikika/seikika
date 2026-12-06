---
date: 2026-11-26
pr: 151
commit: d24fe4bbc9
---

# Consumer action regression checks

- Added a license to a fixture checkout after recording its baseline. Strict mode returned a stale verdict and exit 1. Regression-only mode returned the same verdict and exit 0. It then rejected a CODEOWNERS regression. The baseline stayed byte-identical.
- Setup rejected a valid archive whose supplied checksum differed. The test failed against a scratch copy with the checksum check removed.
- The scheduled, manual, and stable-release workflows exercise the published installer on Linux x64 and ARM64. The pinned release has the CLI and both connector archives with checksums for each target.
