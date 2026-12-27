---
id: D01M9A9DSE75H37K5HM2RZZVMW4
decided: 2026-12-08T07:38:35Z
---

# A package can be installed from any OCI registry with the machine's container credentials

## Decision Outcome

**This amends [D89](D01M7WVNEYS0000000000000000.md). A package has a second identity besides a git
path: `oci://HOST/REPOSITORY:TAG` or `@sha256:…`. `seikika install` pulls it from any OCI
registry. The package is either a layer of type `application/vnd.seikika.package.layer.v0.tar+gzip`
(pushed with `oras push`) or the only layer of an ordinary image. Seikika keeps no registry settings
or tokens. It reads the credentials Docker and Podman stored (`auths`, `credHelpers`, `credsStore`,
`auth.json`), exchanges a Docker identity token as Docker does, and pulls anonymously otherwise. D89's
mirror is `SEIKIKA_PACKAGE_MIRROR=oci://HOST[/PREFIX]`. It serves `github:` packages that
`seikika.lock` already pins, and only those. `seikika.lock` stays `spec → content hash` for every
transport.** This covers the package author SDLC (publishing) and the operator SDLC (installing).
It is the box, distributing.

1. **Enterprises already run an OCI registry and its logins.** Artifact Registry, ECR, ACR, GHCR,
   GitLab, Harbor, Quay, Artifactory and Docker Hub all store OCI artifacts. Their CI runners and
   laptops already log in through `docker login`, `gcloud auth configure-docker`, the ECR credential
   helper or `az acr login`. Reading those files means a private package needs no new secret, role
   or Seikika setting. A repository-read grant across an organization is often harder to get than
   a registry pull role.
2. **The content hash, not the transport, is the pin.** `seikika.lock` already records a hash over
   the package's files (D89 says "archive SHA-256"; the built pin is better). The same hash verifies a
   git checkout, an ORAS artifact, an image, a mirror copy and an `oras pull`.
   [examples/package-registries](../../examples/package-registries/README.md) checks that every route
   pins one hash. A moved tag or a dishonest mirror fails the install.
3. **The cache is keyed by tag or digest, so loading stays offline.** A portal loads from
   `packages/@oci/HOST/REPO/TAG`, and the lock stays a string. A digest-keyed cache would need the
   lock to record the manifest digest (`seikika-lock/v2`), which no consumer needs yet.
4. **Plain images are packages too.** A pipeline that only builds images can publish one with
   `FROM scratch` and `COPY . /`, or with `crane append`. Seikika ignores buildx's attestation
   manifest. It unpacks only regular files and directories inside the package, so a hostile layer
   can't write outside it.
5. **The mirror is untrusted.** It adds no identity, so the manifest stays portable. Unpinned
   packages are refused, so the mirror can only serve content git already vouched for.
6. **Rejected: an `npm:` source.** npm adds a second name, lifecycle scripts and, on some private
   registries, reusable versions. Tier 0 (`npm install --ignore-scripts` and a path include) covers
   a team whose only registry is npm (Q24).
7. **Rejected: a `seikika package pack` or `publish` command.** `oras push` and a reproducible `tar`
   line do the job, and Seikika accepts the directory ORAS packs. A new command would also need its own
   skill (D94).
8. **Rejected for now: signature verification.** Cosign and Notation signatures differ by
   registry, and so does referrers support (GHCR and GitLab have no referrers API). The lock's hash
   is trusted on first use, like D89's git pins.

## More Information

**Status:** ✅

**Where:** [design/packages.md](../design/packages.md) §4.5,
[crates/seikika-cli/src/oci.rs](../../crates/seikika-cli/src/oci.rs),
[examples/package-registries](../../examples/package-registries/README.md), the public guide
`npm/site/src/content/docs/authors/registries.md`, and the guards in
[.seikika/guards/packages.yaml](../../.seikika/guards/packages.yaml).
