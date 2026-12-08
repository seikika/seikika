---
title: Distribute packages through a container registry
description: Publish a private standards package to Artifact Registry, ECR, ACR, GHCR, GitLab, Harbor, Quay, Artifactory or Docker Hub, and install it with the logins your machines already have.
sidebar:
  order: 2
---

Use a container registry when the teams that need your standards package can't all read its Git repository. Most organizations already run a private OCI registry, which stores container images and other artifacts. Their CI runners and laptops already log in to it, and they already have roles for "may pull". A package is one small layer in that registry. Seikika installs it with the credentials your container tools stored. It needs no settings or tokens of its own.

**Availability:** `oci://` packages and `SEIKIKA_PACKAGE_MIRROR` are in the [source build](/start/install/#build-from-source) on `main`. They are not in a release yet. Check your build with `seikika install --help`. The help text mentions `oci://` when it can install from a registry.

Package authors use the publishing sections. Operators who include a package use the installing sections. Both use the provider guide. A runnable check publishes the [file-size package](/packages/file-size/) in every way shown here, installs it in every way shown here, and runs its tests. CI runs that check against local registries. [Registry example and its checks](https://github.com/seikika/seikika/tree/main/examples/package-registries)

## Choose a route

| Route | The author publishes with | The portal includes | Use it when |
|---|---|---|---|
| Git | a Git tag | `github:OWNER/REPO/DIR@TAG` | Every consumer can read the repository |
| Registry artifact | `oras push` | `oci://HOST/REPO:TAG` | Consumers reach a registry, not the repository (recommended) |
| Registry image | `crane append`, `docker buildx`, Kaniko or Buildah | `oci://HOST/REPO:TAG` | Your pipeline can only build and push images |
| Mirror of Git releases | `oras push` to a mirror registry | `github:…@TAG`, unchanged, with `SEIKIKA_PACKAGE_MIRROR` set | CI can't reach GitHub but the lock already pins the package |
| Vendored copy | nothing new | `packages/NAME` | A portal must build with no network |
| Path after `oras pull` | `oras push` of the directory | `vendor/NAME`, a directory | You want no Seikika registry support at all |

Every route ends in the same check. `seikika install` records the package's content hash in `seikika.lock`, a SHA-256 over its files. Later installs compare the files against that hash, whether they came from Git, a registry or a mirror. A tag that someone moves to new content fails the install.

## Publish a package

You need [ORAS](https://oras.land/docs/installation) (the commands were run with 1.3.0) and write access to a repository in your registry. Log in first. The [provider guide](#provider-guide) gives the command for each registry.

### Push an archive with ORAS

From the directory that contains your package directory (here `file-size/`), make a reproducible archive. The `--sort`, `--owner`, `--mtime` and `gzip -n` options keep the bytes the same each time you build it.

```bash
tar --sort=name --owner=0 --group=0 --numeric-owner --mtime=@0 \
  --format=pax --pax-option=delete=atime,delete=ctime \
  -C file-size -cf - . | gzip -9n > package.tgz
```

Push it with Seikika's media types. Replace the registry, repository and version with yours.

```bash
ref=registry.example.com/standards/file-size:0.7.0
layer=application/vnd.seikika.package.layer.v0.tar+gzip
oras push "$ref" --artifact-type application/vnd.seikika.package.v0 \
  --annotation org.opencontainers.image.version=0.7.0 \
  "package.tgz:$layer"
```

To link the release to its source, also pass `--annotation org.opencontainers.image.source=URL` with your repository's URL. ORAS prints `Digest: sha256:…`. Consumers can pin that digest instead of the tag. Publish the directory exactly as it is at your Git tag, `tests/` included, so the registry copy and the Git copy have the same content hash.

The `tar` options are GNU tar's. On macOS, install GNU tar (`gtar`) or push the directory instead.

### Push the directory with ORAS

ORAS can archive the directory itself. Seikika accepts the archive ORAS makes, which keeps the directory's name at its top level.

```bash
oras push registry.example.com/standards/file-size:0.7.0 \
  --artifact-type application/vnd.seikika.package.v0 file-size/
```

This push is not byte-reproducible, because ORAS records file times. The content hash in `seikika.lock` stays the same, because it covers only file names and contents. A directory push can also be fetched with plain `oras pull`, as shown in [Install without Seikika's registry support](#install-without-seikikas-registry-support).

### Push an ordinary image

If your pipeline only builds images, publish the package as an image with exactly one layer. Seikika reads the files at the root of that layer. With [crane](https://github.com/google/go-containerregistry/blob/main/cmd/crane/doc/crane_append.md), append the archive from the previous section to an empty image:

```bash
crane append -f package.tgz -t registry.example.com/standards/file-size:0.7.0
```

With Docker, build this two-line `Dockerfile` with the package directory as the build context:

```dockerfile
FROM scratch
COPY . /
```

```bash
docker buildx build --push --provenance=false --sbom=false \
  -t registry.example.com/standards/file-size:0.7.0 file-size/
```

By default buildx adds a provenance attestation and pushes an image index. Seikika skips the attestation and reads the image, so the default works too. The `--provenance=false --sbom=false` options keep one manifest in the registry. Pass them with the classic Docker image store, where buildx refuses to build with attestations. [buildx attestations](https://github.com/docker/docs/blob/main/content/manuals/build/metadata/attestations/_index.md)

An image with more than one layer is refused. So is a layer with links, devices or paths outside the package. Seikika unpacks only regular files and directories.

### Copy or mirror a release

To copy a package between registries, for example from a central registry to a regional one, use `oras cp`. The `-r` option also copies its signatures and other referrers. The digest stays the same, so a consumer's digest pin keeps working.

```bash
oras cp -r registry.example.com/standards/file-size:0.7.0 \
  mirror.example.com/standards/file-size:0.7.0
```

To serve Git releases from a registry, push each tagged package directory to `MIRROR/OWNER/REPO/DIR:VERSION`. Use lowercase names, and drop any leading `v` from the version. For `github:acme/standards/packages/file-size@v0.7.0`, push to `mirror.example.com/acme/standards/packages/file-size:0.7.0`. See [Install from a mirror](#install-from-a-mirror).

## Install a package

### Include it by tag or digest

Add the package to the `include` list in your portal's `seikika.yaml`:

```yaml
include:
  - package: oci://registry.example.com/standards/file-size:0.7.0
    with: {name: module-size, kind: RustFile, files: [src/**/*.rs], limit: 800}
```

Use `@sha256:…` in place of `:0.7.0` to pin the digest. A spec without a tag or digest is refused, because `latest` can change under you. Then install and commit the lock:

```bash
seikika install .seikika
seikika validate .seikika
git add .seikika/seikika.yaml .seikika/seikika.lock
```

`seikika install` prints the cache directory and the manifest digest, for example
`package oci://registry.example.com/standards/file-size:0.7.0 → ~/.cache/seikika/packages/@oci/registry.example.com/standards/file-size/0.7.0 (sha256:…)`.
Loading the portal reads that directory and does not contact the registry. In CI, run `seikika install --frozen .seikika` after the registry login step. It fails if `seikika.lock` lacks the package or the content differs.

### How Seikika finds credentials

Seikika keeps no registry settings. For the registry host in the spec, it reads, in order:

1. Docker's `config.json` (`$DOCKER_CONFIG`, else `~/.docker`). It reads an `auths` entry, a `credHelpers` entry for the host, or the `credsStore`. `docker login`, `oras login`, `gcloud auth configure-docker` and the ECR credential helper write these.
2. Podman's `auth.json`: `$REGISTRY_AUTH_FILE`, else `$XDG_RUNTIME_DIR/containers/auth.json`. `podman login`, Buildah and Skopeo write this file.
3. Otherwise the pull is anonymous, which works for public packages.

Seikika answers the registry's challenge, either a token exchange (`Bearer`) or `Basic`. If the stored entry is a Docker `identitytoken`, a refresh token like the one `az acr login` leaves, Seikika exchanges it at the registry's token service for a pull-only token, as Docker does. HTTPS uses your operating system's trust store, and `HTTPS_PROXY` is honored. Plain HTTP is used only for `localhost` and loopback addresses.

### Install from a mirror

Set `SEIKIKA_PACKAGE_MIRROR=oci://HOST[/PREFIX]` to fetch `github:` packages from a registry instead of Git. Use the layout in [Copy or mirror a release](#copy-or-mirror-a-release). The manifest stays unchanged. The mirror is not trusted: Seikika fetches a package from it only if `seikika.lock` already pins that package, and the content must match the pin. Pin from Git once, with the variable unset, and commit the lock. After that, CI can install with the variable set.

```bash
SEIKIKA_PACKAGE_MIRROR=oci://mirror.example.com seikika install --frozen .seikika
```

### Install without Seikika's registry support

A directory pushed with ORAS is a plain directory after `oras pull`. Include it by path and skip `seikika install`. `seikika.lock` then pins nothing for it, so review changes to that directory as you would any vendored code.

```bash
oras pull registry.example.com/standards/file-size:0.7.0 -o .seikika/vendor
```

To keep a reviewed copy in the portal with its source and hash recorded, run `seikika vendor oci://registry.example.com/standards/file-size:0.7.0 --portal .seikika` after `seikika install`. Then include `packages/file-size`.

## Provider guide

The table summarizes how a consumer gets pull-only access. The sections after it give the commands. Each section lists the sources behind it. None of these steps was run against the hosted service, except the anonymous pulls from GHCR and Docker Hub noted below. The local check exercises each credential mechanism they use.

| Registry | Address | Pull-only access | CI without a stored secret |
|---|---|---|---|
| Google Artifact Registry | `LOCATION-docker.pkg.dev/PROJECT/REPO/NAME` | `roles/artifactregistry.reader` | Workload Identity Federation |
| Amazon ECR | `ACCOUNT.dkr.ecr.REGION.amazonaws.com/NAME` | `ecr:GetAuthorizationToken`, `ecr:BatchGetImage`, `ecr:GetDownloadUrlForLayer` | An OIDC IAM role |
| Azure Container Registry | `NAME.azurecr.io/NAME` | `AcrPull` | `azure/login` with OIDC |
| GitHub Container Registry | `ghcr.io/OWNER/NAME` | `read:packages`, or package access for a repository | `GITHUB_TOKEN` with `packages: read` |
| GitLab Container Registry | `registry.gitlab.com/GROUP/PROJECT/NAME` | A token with `read_registry` | `CI_JOB_TOKEN` |
| Harbor | `HOST/PROJECT/NAME` | A robot account with Pull Repository | Store the robot account's token as a CI secret |
| Quay | `quay.io/ORG/NAME` | A robot account with Read | Robot federation |
| JFrog Artifactory | Your instance's Docker repository host | A read permission | `jfrog/setup-jfrog-cli` with OIDC |
| Docker Hub | `docker.io/ORG/NAME` | An access token with Repo Read-only | OIDC connections (Team and Business plans) |

### Google Artifact Registry

Container Registry (`gcr.io`) shut down on March 18, 2025. Use an Artifact Registry Docker repository. `gcloud artifacts docker upgrade migrate` moves `gcr.io` repositories to it.

```bash
gcloud auth configure-docker europe-docker.pkg.dev
```

This adds `"europe-docker.pkg.dev": "gcloud"` to `credHelpers` in Docker's `config.json`. Seikika then runs `docker-credential-gcloud` for each install. Grant consumers `roles/artifactregistry.reader` on the repository. In GitHub Actions, use `google-github-actions/auth` with `token_format: access_token`. Then run `docker login` with the username `oauth2accesstoken` and that token. To keep a copy of another registry, create a remote repository. Sources: gcloud SDK 570 help, and running `configure-docker` (the `credHelpers` entry); [example workflow](https://github.com/google-github-actions/example-workflows/blob/main/workflows/deploy-cloudrun/cloudrun-docker.yml).

### Amazon ECR

```bash
aws ecr get-login-password --region eu-west-1 | docker login --username AWS \
  --password-stdin 123456789012.dkr.ecr.eu-west-1.amazonaws.com
```

Or install `docker-credential-ecr-login` and add the host to `credHelpers` with the value `ecr-login`. A consumer's IAM policy needs `ecr:GetAuthorizationToken` on `*`, plus `ecr:BatchGetImage` and `ecr:GetDownloadUrlForLayer` on the repository. In GitHub Actions, use `aws-actions/configure-aws-credentials` with `role-to-assume`, then `aws-actions/amazon-ecr-login`. ECR answers with a `Basic` challenge, which Seikika supports. Replication and pull-through cache rules keep copies in other regions or accounts. A user report says ECR rejects `oras cp -r` when it copies a signature that refers to the package. [aws-cli example](https://github.com/aws/aws-cli/blob/develop/awscli/examples/ecr/get-login-password.rst), [credential helper](https://github.com/awslabs/amazon-ecr-credential-helper), [amazon-ecr-login](https://github.com/aws-actions/amazon-ecr-login), [containers-roadmap #2783](https://github.com/aws/containers-roadmap/issues/2783)

### Azure Container Registry

```bash
az acr login --name contoso
```

`az acr login` runs `docker login` with the username `00000000-0000-0000-0000-000000000000` and an ACR refresh token. Docker stores the token as an `identitytoken`, and Seikika exchanges it at `https://contoso.azurecr.io/oauth2/token`. The token is short-lived, so log in again when an install reports that the token was refused. Without Docker, run `az acr login --name contoso --expose-token`. Pass its `accessToken` to `oras login contoso.azurecr.io --password-stdin` with the same all-zero username. Grant consumers `AcrPull`. In GitHub Actions, use `azure/login` with OIDC, then `az acr login`. Geo-replication and artifact cache rules keep copies. [Azure CLI `acr login` source](https://github.com/Azure/azure-cli/blob/dev/src/azure-cli/azure/cli/command_modules/acr/custom.py), [ACR OAuth](https://github.com/Azure/acr/blob/main/docs/AAD-OAuth.md), [ACR roles](https://github.com/Azure/acr/blob/main/docs/roles-and-permissions.md)

### GitHub Container Registry

```bash
echo "$CR_PAT" | docker login ghcr.io -u USERNAME --password-stdin
```

GHCR accepts only a personal access token (classic). It needs the `read:packages` scope. In a workflow, `GITHUB_TOKEN` with `permissions: packages: read` can pull packages that are linked to the repository. For another repository, add it under the package's **Manage Actions access**. GHCR has no OCI referrers API. ORAS stores signatures under fallback tags instead. An anonymous `seikika install` of a public GHCR image, through an HTTPS proxy with a private CA, completed the token exchange and read the manifest. [Working with the Container registry](https://github.com/github/docs/blob/main/content/packages/working-with-a-github-packages-registry/working-with-the-container-registry.md)

### GitLab Container Registry

```bash
echo "$DEPLOY_TOKEN" | docker login registry.gitlab.com -u DEPLOY_TOKEN_USER --password-stdin
```

Use a deploy, project or group token with the `read_registry` scope. In GitLab CI, log in with `$CI_REGISTRY_USER` and `$CI_REGISTRY_PASSWORD`. Or use `$CI_JOB_TOKEN` with the username `gitlab-ci-token`. To pull from another project, add yours to that project's job token allowlist. GitLab doesn't fully implement the referrers API. Its dependency proxy caches only Docker Hub images. [GitLab container registry docs](https://gitlab.com/gitlab-org/gitlab/-/tree/master/doc/user/packages/container_registry)

### Harbor

```bash
echo "$ROBOT_TOKEN" | docker login harbor.example.com -u 'robot$standards-reader' --password-stdin
```

Create a robot account with the Pull Repository permission on the project. Quote the username in a shell: it contains `$`. Replication and proxy-cache projects keep copies, signatures included. [Robot accounts](https://github.com/goharbor/website/blob/main/docs/administration/robot-accounts/_index.md)

### Quay

```bash
echo "$ROBOT_TOKEN" | docker login quay.io -u 'myorg+standards' --password-stdin
```

Give a robot account Read on the repository. Quay supports the referrers API. Its source accepts custom artifact types by default. That was read from Quay's source and not run against quay.io or Red Hat Quay. If your instance refuses `oras push`, publish an ordinary image. [quay-docs](https://github.com/quay/quay-docs)

### JFrog Artifactory

```bash
oras login artifactory.example.com -u USERNAME --password-stdin
```

Log in with an access token, using the host name of your instance's Docker repository. In GitHub Actions, `jfrog/setup-jfrog-cli` with `oidc-provider-name` outputs a user and token for that login. Artifactory's own documentation was not reachable for this guide. Confirm the host form and permission names with your administrator. [setup-jfrog-cli](https://github.com/jfrog/setup-jfrog-cli/blob/master/action.yml)

### Docker Hub

```bash
echo "$DOCKERHUB_TOKEN" | docker login -u USERNAME --password-stdin
```

Write the spec as `oci://docker.io/ORG/NAME:TAG`. Seikika uses the credentials Docker stored for Docker Hub. A personal access token needs Repo Read-only to pull private repositories. An anonymous `seikika install` of `docker.io/library/busybox:1.37` downloaded the image's layer. It then refused the layer because the image contains links, which shows the safety check on a real image. [OCI artifacts on Docker Hub](https://github.com/docker/docs/blob/main/content/manuals/docker-hub/repos/manage/hub-images/oci-artifacts.md)

## Fix an install error

| Error contains | What happened | Fix |
|---|---|---|
| `no credentials found` | Docker and Podman have no login for the host | Run the provider's login, then install again |
| `isn't on PATH (docker-credential-<name>)` | `config.json` names a credential helper that isn't installed | Install the helper or remove its entry |
| `identity token … was refused` | The stored refresh token expired or was revoked | Log in again, for example `az acr login` |
| `doesn't match seikika.lock` | The tag now points at different content | Ask the author whether the release changed. To accept it, remove the entry from `seikika.lock`, delete the cache directory that install printed, and install again |
| `needs exactly one` or `not a tar or tar.gz layer` | The image has several layers, or the layer isn't an archive | Publish one layer, as in [Publish a package](#publish-a-package) |
| `a package holds only files` | The layer contains links or devices | Archive only regular files and directories |
| `no tag or digest: pin a version` | The spec has neither `:TAG` nor `@sha256:…` | Add the version |
| `not pinned in seikika.lock` | `SEIKIKA_PACKAGE_MIRROR` is set for a package that isn't locked | Unset the variable, install from Git once, and commit the lock |

## Limits

- Seikika doesn't verify Cosign or Notation signatures. The hash in `seikika.lock` is trusted from the first install. Review it the way you review a lockfile change, or verify a signature with your registry's tools before you update the lock.
- An npm registry can carry a package only as a tarball that you unpack and include by path. Seikika can't install from npm. See the [registry research log](https://github.com/seikika/seikika/blob/main/docs/research-log/2026-12-07-standards-packages-through-private-npm-and-oci-registries.md).
- Seikika fetches each tag once per machine. Install into a fresh cache, as CI does, to notice a moved tag.
