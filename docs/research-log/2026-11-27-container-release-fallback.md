---
date: 2026-11-27
pr: 144
commit: b528705d73
---

# Container release fallback

An empty Docker config received `unauthorized` from GHCR for `0.2.1`. The staging script from `v0.2.1` fetched and checksum-verified all 12 Linux archives from GitHub Releases. Docker Buildx assembled the amd64 image with the cloud proxy CA mounted during the OpenFGA download. Running the image printed `seikika 0.2.1` and `OpenFGA v1.22.1`. The release's [image job](https://github.com/seikika/seikika/actions/runs/45905645699/job/140207048738) built amd64 and arm64 with the tagged Dockerfile.
