---
date: 2026-11-23
pr: 73
commit: c0e14dc2fd
---

# Consumer install vs other binary CLIs

**Context:** D90

The install page, quickstart and README led with `git clone` of this repo plus `scripts/install-release.sh`. That script only downloads release archives. Sample, read from each project's README or install doc before scoring: cargo-dist v0.34.0 (release body: `curl …/cargo-dist-installer.sh | sh`), uv, ruff, pixi, mise (curl of a hosted installer), cargo-binstall (curl of a raw script, then brew), ripgrep, fd, bat, just, gh, helm, shellcheck, actionlint, trivy, cosign, zizmor (package manager and/or release archives; cosign's `git clone` is under Developer Installation; actionlint's download script is a later section and does not clone). None of the user-install sections lead with a clone. v0.1.1 already publishes `seikika-cli-installer.sh`, `seikika-connector-workspace-installer.sh`, `seikika-connector-runner-installer.sh` and the PowerShell twins; the release notes print the curl lines. Unauthenticated `HEAD` of the shell installer is 302. Ran all three with `CARGO_DIST_FORCE_INSTALL_DIR` and `INSTALLER_NO_MODIFY_PATH=1`: each checked its SHA-256, installed `seikika`, `seikika-connector-workspace` and `seikika-connector-runner`, `seikika --version` printed `0.1.1`, and `seikika doctor` on the starter is `ok` with both binaries on `PATH` and `MISSING` with only `seikika`. crates.io sparse index `to/ol/seikika-cli` is 404, so cargo-binstall is not a working channel yet. Homebrew, npm and aqua stay deferred. PowerShell installers were not executed here.
