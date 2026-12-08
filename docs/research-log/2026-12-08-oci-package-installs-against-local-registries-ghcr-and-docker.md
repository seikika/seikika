---
date: 2026-12-08
---

# OCI package installs against local registries, GHCR and Docker Hub

**What was checked.** Whether the `oci://` package source and `SEIKIKA_PACKAGE_MIRROR`
([D01M9A9DSE75H37K5HM2RZZVMW4](../decisions/D01M9A9DSE75H37K5HM2RZZVMW4.md)) install
`packages/file-size` 0.7.0 by every publish route in the guide, and with each credential mechanism
hosted registries use. This ran in a cloud session on top of `3ed3385`, with the uncommitted change
built as `target/debug/seikika`. Tools: CNCF Distribution 3.0.0, oras 1.3.0 and crane 0.20.6 from
their SHA-256-pinned releases (`scripts/ci-tools.sh`), Docker Engine 29.9.3 with buildx 0.39.0 (a
daemon started in the session with `--bridge=none`), OpenSSL 3.0.13 and Python 3.13.

**Command.** `PATH="$TOOLS:$PATH" python3 examples/package-registries/check.py`, which
`mise run test:package-registries` runs. The private registry used token auth: a token service in the
script signs Ed25519 JWTs that Distribution trusts through a JWKS. Integration tests:
`cargo test -p seikika-cli --test oci` (8 tests, a fake registry with Bearer, Basic and refresh-token
grants).

**Result: 25 of 25 checks passed; 24 of 24 with no Docker daemon (the buildx route skipped).**
- `oras push` of an archive, `oras push` of the directory, `crane append`, and `docker buildx build
  --push` installed, and the package's own tests passed in the consumer. buildx pushed an image index
  with its attestation, and Seikika picked the image.
- Every route, git included, pinned one content hash (`9f4ac0f9…`), once the archive kept `tests/`.
- A tag moved to other content failed `seikika install`. A pull-only identity was refused a push.
- `oras login` entries, a `credHelpers` helper, Podman's `auth.json` through `REGISTRY_AUTH_FILE`, and
  a Docker `identitytoken` all worked. A real `docker login` against the token service saved an
  `identitytoken`, as with ACR, once the service returned a refresh token for Docker's
  `offline_token=true`. Seikika exchanged it with a `refresh_token` grant. A revoked one failed with
  a message to log in again.
- `SEIKIKA_PACKAGE_MIRROR` served the pinned `github:` package with git unreachable, and refused
  an unpinned one. `oras cp -r` kept the digest a consumer pinned. `seikika vendor` worked with the
  registry stopped.

**Two things found while building the check.**
- containerd (and so `docker buildx`) asks for a token with OAuth2 `POST` first, and Docker's login
  uses `GET` with `offline_token=true`. A token service that implements only one breaks one client.
- A mirror copy built from the package without `tests/` hashed differently from the git checkout.
  Publishing the directory exactly as the tag has it is the documented rule.

**Hosted registries.** Anonymous `seikika install` was run against two public registries, through
the session's HTTPS proxy and its private CA (`SSL_CERT_FILE`):
- `oci://ghcr.io/oras-project/oras:v1.3.0` completed GHCR's Bearer token exchange and read the
  manifest. It was then refused as a 5-layer image, as designed.
- `oci://docker.io/library/busybox:1.37` resolved Docker Hub's multi-platform index and downloaded
  the layer. It was then refused at its first hard link (`bin/[[`), as designed.

No authenticated hosted registry was used. Provider facts in the public guide come from the
providers' documentation repositories and tool sources, as the guide cites. Vendor documentation
sites (cloud.google.com, docs.aws.amazon.com, learn.microsoft.com, docs.github.com, docs.gitlab.com,
docs.docker.com, oras.land and others) were blocked from the session. Running
`gcloud auth configure-docker` in a scratch `HOME` wrote `credHelpers` with `"gcloud"`.

**Limits.** No Artifactory or Quay instance was reachable, and their sections say so. ECR's Basic
challenge is covered only by the fake registry in the integration tests.
