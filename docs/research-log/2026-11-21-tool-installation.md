---
date: 2026-11-21
commit: 5d7a3c553e
---

# Tool installation

**Context:** D01M800DHD0Z1RTPH7CM46GZS3B

Read from sources: mise 2026.11.12 (`mise.lock`, aqua and github backends verifying checksums, attestations, Cosign, SLSA, minisign; `pipx:` aliases the pypi backend; mise-action's `sha256` input), aqua (2,392 registry packages; recipes for actionlint, zizmor and ruff with checksums or attestations), proto 0.64.0 (checksums), asdf (none in core), DotSlash. `seikika tools install portal --via uv` installed ruff 0.14.0 from the pin into a scratch tool directory; `tools config --for mise|aqua|pypi` printed correct configs for the three tools. **Not verified:** `--via mise`. The session's permission policy refused downloading and running mise. actionlint 1.7.12's published checksum for linux_amd64 matches `scripts/ci-tools.sh`.
