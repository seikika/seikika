# Standards packages through OCI registries

This example publishes a real standards package, [`packages/file-size`](../../packages/file-size/),
to a private OCI registry in each documented way. It then installs that package in each documented
way and runs the package's own tests in the consuming portal. Use it to check a change to
`seikika install` or to the [registry guide](https://seikika.com/authors/registries/). You can also
copy the commands it runs when you publish your own package. This example is about the box: it
covers how Seikika carries and pins standards (D89, [packages design §4.5](../../docs/design/packages.md)).
The registries are local, so no cloud account or credentials are needed.

Run `seikika install --help` and look for `oci://` to check whether your CLI supports registry
sources. CI runs this example against the source build in the `acceptance` job.

## Run it

You need the CLI from a source checkout. You also need `oras`, CNCF Distribution's `registry` and
`crane` on `PATH`. `scripts/ci-tools.sh` installs each one at a SHA-256-pinned release. Docker is
optional: the `docker buildx` path runs only when a Docker daemon answers.

```sh
scripts/ci-tools.sh "$HOME/.local/registry-tools" oras registry crane
PATH="$HOME/.local/registry-tools:$PATH" mise run test:package-registries
```

`mise run test:package-registries` builds the CLI and runs `python3 examples/package-registries/check.py`.
Add `--json FILE` to that script to save the results. Each check prints `ok`, `FAIL` or `skip` and
what it saw. The last line is a count. When every check passes, it reads like this:

```text
25 of 25 checks passed or skipped
```

On a failure, the script keeps its work directory and prints its path. Each registry's log is in
`private/registry.log` and `mirror/registry.log` inside that directory.

## What it sets up

| Piece | Stands in for |
|---|---|
| A CNCF Distribution 3.0 registry with token authentication. Its token service, in `check.py`, signs Ed25519 JWTs and answers Docker's `GET` token request (with a refresh token for `offline_token=true`) and OAuth2 `POST` password and refresh grants. | A private registry that answers `401` with a `Bearer` challenge, as GHCR, GitLab, Docker Hub, ACR and Harbor do. ECR's `Basic` challenge is covered by `crates/seikika-cli/tests/oci.rs` |
| Two identities: `publisher` can pull and push, `reader` can only pull | A publishing CI identity and a pull-only consumer role or robot account |
| A second Distribution registry without authentication | An internal mirror or a registry that allows anonymous pulls |
| A git repository served from a `file://` URL through `SEIKIKA_GIT_URL` | The package's GitHub repository |
| An isolated `HOME`, `DOCKER_CONFIG` and Seikika cache for each consumer | A fresh CI runner |

## What each check proves

| Check | Claim |
|---|---|
| `auth.reader-cannot-push` | A pull-only identity is refused a push |
| `publish.oras-artifact` | `oras push` of a reproducible `tar.gz` with Seikika's media types works |
| `publish.oras-directory` | `oras push` of the package directory works without building an archive |
| `publish.crane-image` | `crane append` publishes the package as an ordinary one-layer image |
| `publish.docker-buildx` | `docker buildx build --push` with the guide's two-line `Dockerfile` (`FROM scratch`, `COPY . /`) works, including buildx's default attestation index |
| `consume.<path>` | `seikika install` pulls each publish path by tag (and the artifact by digest), and `seikika test` passes the package's own tests |
| `consume.frozen` | `seikika install --frozen` with a committed `seikika.lock` works in a fresh cache, as in CI |
| `consume.moved-tag-refused` | A tag republished with other content fails the content hash in `seikika.lock` |
| `auth.credential-helper` | A `credHelpers` entry in Docker's `config.json` supplies the login, as `gcloud auth configure-docker` and the ECR helper set up |
| `auth.podman-auth-json` | Podman's `auth.json` (`REGISTRY_AUTH_FILE`) supplies the login |
| `auth.identity-token` | A Docker `identitytoken` is exchanged for a pull token. With a daemon, a real `docker login` writes it, as `az acr login` does for Azure Container Registry |
| `auth.identity-token-revoked` | A revoked identity token fails with a message to log in again |
| `auth.no-credentials-hint` | Without credentials, the error names the login command for each major provider |
| `consume.oras-pull-directory` | Without `seikika install`, `oras pull` of a directory push plus a path `include` works |
| `consume.github-git` | `github:` from git, the existing path, pins the same package |
| `publish.mirror`, `consume.mirror-pinned` | With `SEIKIKA_PACKAGE_MIRROR`, a pinned `github:` package installs from a registry while git is unreachable |
| `consume.mirror-unpinned-refused` | The mirror is untrusted: a package that `seikika.lock` does not pin is refused |
| `publish.oras-copy` | `oras cp -r` to another registry keeps the digest that a consumer pinned |
| `consume.pin-from-the-reference` | The pin is the digest that the [package identity reference](../../docs/reference/package-identity.md) specifies, computed here without Seikika |
| `consume.same-content` | Every path, git included, pins one content hash in `seikika.lock` |
| `consume.vendor` | `seikika vendor` copies the package into the portal, and its tests pass with the registry stopped |

Hosted registries are not exercised here. The [registry guide](https://seikika.com/authors/registries/)
says, for each provider, which facts come from its documentation and which were run.

## Sources

- [Packages design](../../docs/design/packages.md) and the [package author SDLC](../../docs/design/package-author-sdlc.md)
- [Distribution token authentication](https://distribution.github.io/distribution/spec/auth/token/) and [OAuth2 token requests](https://distribution.github.io/distribution/spec/auth/oauth/)
- [ORAS: pushing and pulling](https://oras.land/docs/how_to_guides/pushing_and_pulling)
- [crane append](https://github.com/google/go-containerregistry/blob/main/cmd/crane/doc/crane_append.md)
- [Docker credential stores and helpers](https://docs.docker.com/reference/cli/docker/login/#credential-stores)
