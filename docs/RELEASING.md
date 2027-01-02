# Releasing Seikika

When the release workflow runs for a version tag, it builds and releases every binary we distribute (D90).

## Continuous release (Changesets-compatible)

Contributors add release intent in `.changeset/*.md`. Node 24 runs
`scripts/release/apply.ts` directly. The published Changesets reader, release planner
and applicator calculate npm versions, dependent releases and changelogs. Seikika
projects its portable names onto one private package for planning, then applies that
version to Cargo and the package YAML. The public npm packages and the Python connector SDK have independent versions.

The registry in `.changeset/config.json` lists special cases (`seikika`, plugins) and
**`includes` globs** for `packages/*/seikika-package.yaml` and `actions/*/action.yml`,
so new packages/Actions are versioned without editing every name into the config.
Changeset frontmatter still uses logical names: package YAML `name:` for packages,
`actions/<dirname>` for Actions (see `.changeset/README.md`).

1. Merge a feature PR with a changeset. GitHub opens **Version Packages** or updates
   the existing PR with the accumulated versions, changelogs and lockfiles.
2. Review the diff and checks. For npm version changes, the required merge check
   includes a clean Astro build with the candidate tarballs and any unchanged
   dependencies installed at their exact public versions. Leave the PR open to
   collect more changes. **Merge
   it into main when you want those versions released.** The next changeset starts
   the next PR. Closing the PR with pending intent schedules regeneration.
3. The publishing workflows verify that GitHub associates the pushed SHA with
   that merged, same-repository PR, and wait for green main CI on the exact SHA.
   Existing environment protection rules still apply. Follow the matching runs:

| Versions changed by the reviewed merge | Automatic release |
|---|---|
| Public npm manifest | Pack the public tarballs and rehearse the approved selection. Upload the changed packages in dependency order, then install the exact versions and verify their provenance. |
| Python SDK manifest | Build the sdist and wheel, install the wheel in a clean environment, publish the tested files to PyPI, and install the exact registry version. |
| Cargo workspace | Reconcile changed review inputs in CI. Rehearse both image architectures, package the workspace and compile the downstream SDK. Publish the crates and run registry smoke tests. Then create `vX.Y.Z` on the reviewed SHA and dispatch cargo-dist on that tag to build the binaries, GitHub Release, image and installer smoke checks. |
| Multiple lanes | Each affected lane runs against the same commit. Track each run through its final smoke checks. |

### Upgrading a portal from 0.5 to 0.6

Validate a copy of the portal with the new CLI before deploying it. The 0.6
reference portal shows the updated manifest and matching permission expectations.

1. Remove custom `fields` from `Group` and `User`. Keep their connector bindings
   and map onto the core fields. For example, map the user's display name to `name`.
   Put organization-specific fields in a namespaced `kindExtensions` entry.
2. Replace CODEOWNERS `authority.teamField` with group `externalIds` such as
   `github:acme/payments`. Review the group membership and ownership tuples your
   OpenFGA model accepts, as the core derives those tuples where the model supports them.
3. Give every continuing waiver an explicit UTC `expires` date. Review
   expired waivers and pin the files supporting any exception that should lapse when evidence changes.
4. Run `seikika validate`, `seikika test`, and a reference derive before and after
   the upgrade. Check that an intended owner still has access and a reader outside
   the intended group is refused. For a served portal with shared Postgres and
   OpenFGA, rehearse the policy transition against a copy of its existing store.

[Reserved kind bindings and CODEOWNERS](design/reserved-kinds.md) ·
[Updated reference portal](../examples/reference-portal/seikika.yaml) ·
[Shared policy rollout](../npm/site/src/content/docs/operators/access.md#roll-out-a-shared-policy-on-postgres)

### Protect the release PR App credential

Before merging this workflow, a repository admin should configure the following in
**Settings → Environments**. GitHub can automatically create an environment named by a
workflow, so create it and set its protection rules before supplying the key.

1. Create the environment `version-packages`. Under **Deployment branches and tags**,
   choose **Selected branches and tags** and add one **Branch** rule for the exact name
   `main`. Any workflow running on an allowed ref can request this environment. Require
   review for changes to main, especially changes under `.github/workflows/`.
2. Install the GitHub App on this repository with **Contents** and **Pull requests**
   set to **Read and write**. In the `version-packages` environment, add the environment
   variable `VERSION_PACKAGES_APP_CLIENT_ID` and the environment secret
   `VERSION_PACKAGES_APP_PRIVATE_KEY` (the full PEM). Keep the private key exclusively
   in this environment. If migrating an existing repository or organization secret,
   remove this repository's access to the broader copy and retire the old App key after
   verifying its replacement and any other installations that use it.
3. For automatic PR updates, leave **Required reviewers** off here. Merging the
   generated PR is the release approval. Enabling environment reviewers adds an approval
   before each candidate-writer job can access the key, including runs with an empty queue.

After the change reaches main, run **Actions → Version Packages → Run workflow** on
`main` with pending changesets. Verify the App opens or updates the PR and normal PR CI
starts. Leave the PR open during this check. Closing the reserved PR without merging
requests a new main-branch run. Only the main writer references the environment and
uses the short-lived installation token. A missing App credential fails the writer.

The OIDC publishers use separate main-only environments named `npm-publish`, `pypi-publish` and `crates-io-publish`.
[GitHub environment protection rules](https://docs.github.com/en/actions/reference/workflows-and-actions/deployments-and-environments)
· [GitHub token event behavior](https://docs.github.com/en/actions/concepts/security/github_token)

**Retry.** Rerun the failed jobs on their original run after fixing the cause. The
publishers compare an existing version with the archive approved for that release.
npm uses the SHA-512 integrity field. Cargo uses the crates.io index SHA-256 checksum
and rejects yanked versions. The automatic portable release checks every crate checksum
again before creating the tag. A mismatch stops the run. Inspect the original artifacts
and registry version before deciding whether to prepare a new version. The tag step checks the remote
target, refuses to move an existing tag, and reuses an existing cargo-dist run. If
cargo-dist itself failed, rerun its failed jobs on the original tag. A dispatch is
necessary because tag pushes by the built-in Actions token do not start another
workflow. For a changed source tree, use a new changeset and review the next PR.

Maintainer-run apply (without the Version PR):

```bash
corepack enable pnpm
pnpm install --frozen-lockfile
pnpm build
node scripts/release/apply.ts --list-registry
node scripts/release/apply.ts --dry-run
node scripts/release/apply.ts
```

Run the fixtures, the offline npm pack/install suite, and the scratch Git workflow rehearsal
with Python, Node/npm, Cargo and Git:

```bash
pnpm --filter seikika-release-tools check
python3 scripts/test-apply-changesets.py
python3 scripts/test-npm-changesets.py
python3 scripts/test-version-packages.py
python3 scripts/test-merged-release.py
python3 scripts/test-publication-integrity.py  # also needs PyYAML, jq, curl, and OpenSSL
```

Run the applicator in a clean checkout. Preview and apply validate the same proposed
writes and removals. Apply stages replacements and restores the original files on an
ordinary write or removal failure. Use one planner per checkout. After a hard process
interruption, discard the disposable checkout and regenerate from the same base.
Empty queues succeed without generating a release. After a
manual portable bump, run `cargo update --workspace` and review `Cargo.lock` too.
The workflow does that step when `Cargo.toml` changes.

The workflow regenerates the reserved `changeset-release/version-packages` branch
from the checked-out main commit. It checks the remote base and pushes with an
explicit lease. If main advanced or the lease fails, rerun from current main. A
branch push and a PR creation are separate operations. If PR creation is denied,
look up the candidate SHA, compare it against current main and have a maintainer
open the PR from that branch or retry the workflow. A retry can reuse a candidate
with the same parent and tree. A successful run with an empty queue leaves any old
branch alone. The release owner can inspect it before deciding its disposition.

### npm release planning

The `npm` include lists the public npm manifests consumed by the publish workflow.
In another checkout use `{"kind":"npm","globs":["modules/*/package.json"]}` for a
directory of public workspaces, or register an individual `npm` manifest by name and
path. Keep private apps outside these globs. The same CLI accepts `--root PATH` for
an npm-only repository with a `.changeset/config.json` and no Cargo registry entry.
Register every public dependent that should get an automatic release.

| Release input | Candidate behavior |
|---|---|
| Python SDK name | Changesets bumps the static `[project].version` of the registered `pyproject.toml` and writes its adjacent changelog. Use a stable three-part version. |
| Public npm name | Apply its highest requested bump to its own stable `X.Y.Z` and add a section to its adjacent `CHANGELOG.md`. |
| Portable name | Apply the highest portable bump to Cargo and all package YAML. The CLI, connectors and Actions ship on that tag. Naming `seikika-operator` also requests a portable release. Its `plugin.json` version is maintained separately. |
| Both names | Plan both sets of edits before consuming any intent. An npm major alone cannot raise the Cargo version. |
| Internal npm range | Changesets evaluates npm semver ranges, including unions. An out-of-range runtime, optional or peer dependency triggers a dependent patch unless it already has a release. A dev-only update can rewrite the range without bumping the dependent. When both packages release, the SDK can advance a compatible lower bound too. Authors should request a major explicitly for breaking peer contracts. |
| npm lockfile | Support linked workspaces and standalone manifests in root `package-lock.json` v3, or a lockless npm project. Review workspace versions and ranges, then run `npm ci` when locked. An unregistered locked importer whose range would break must be aligned before release planning. |
| pnpm lockfile | Use workspace links with `workspace:*`, `workspace:^` or `workspace:~` between registered packages. pnpm resolves these at pack time. Linked importer paths and specifiers stay valid in the lock. Check with a frozen install and inspect the packed manifests. |

Changeset frontmatter, independent maximum bumps, dependent releases and the
separation of versioning from publishing follow the [upstream release
model](https://github.com/changesets/changesets/blob/e7b07117723c9c24568a48a35638aa582958315e/docs/guide/technical-decisions.md).
The SDK renders multiline summaries and dependency notes. Changesets in a single file
may name several portable aliases. Their highest bump determines that file's changelog
heading. The local config supports exact registered npm names in fixed or linked groups.
Use a single planner per checkout and stable patch, minor or major intents. Prereleases,
snapshots, skipped/private npm packages, npm aliases, relative workspace protocols and
custom changelog scripts are outside the supported contract. Source archives and fixtures
can run without Git history, so changelogs do not require commit links. The legacy
`python3 scripts/apply-changesets.py` entry point delegates to the same Node command.
For a new public package, opt into planning and separately update the publish allowlist and trust
configuration described under [Public npm packages](#public-npm-packages).


### Cross-ecosystem release graph

A changeset can name a registered crate, npm package, Seikika package, Action,
plugin, or declared private input. Review **Release impact** on Version Packages.
It explains the requested and inferred releases, compatibility checks, build work
and publication order. The candidate also commits `.changeset/release-plan.json`
(schema version 1). A merge remains the release decision.

Configure `releaseGraph.edges` in `.changeset/config.json`. Each rule goes **from
the producer to the consumer**. Names have no language-specific meaning to the
graph. For example, a future npm installer for a Rust CLI could declare:

```json
[
  {"from":"seikika-cli","to":"@example/cli","on":"release","effect":"patch","reason":"Distributes the exact Rust CLI."},
  {"from":"distribution/archives","to":"@example/cli","effect":"publishAfter","reason":"Requires downloadable platform binaries."}
]
```

Register the wrapper as a public npm manifest and explicitly onboard its publisher
before using this example. A wrapper-only installer change can ship independently.
Its packaging adapter can read the exact Rust version from `resolvedVersions`
using `units["seikika-cli"]` and must verify the downloaded archive's digest.
A library consumer can supply its own verified-publication and upload adapters to
`publishArtifacts` in `scripts/release/publication.ts`.

| Rule or input | Behavior |
|---|---|
| `patch`, `minor`, `major` | Request a minimum bump of the consumer's release unit. A higher author or SDK bump wins. Explicit graph rules and native npm dependent releases propagate to a fixed point. |
| `build` | Include the consumer's build, without independently requesting a version. Build work can propagate through more rules. |
| `verify` | List the compatibility check for the consumer. The owner supplies the executable check in CI. For example, the package fixture loop exercises Seikika packages, and the mise consumer workflow exercises Actions against the selected binary. A recorded obligation alone does not establish compatibility. |
| `publishAfter` | Require the producer to be available before publishing the consumer. Scheduled producers take precedence; an already-released prerequisite must be verified by the adapter. Ordering rules do not create releases. |
| `on` | Default `change` tracks the named source or inferred work. `release` watches the source's version even when another member requested the shared tag. |
| `inputs` and `outputs` | Inputs are unversioned logical names. Outputs map names to built directories. A changed digest activates rules, even if the npm semver range stayed compatible. |

Cargo metadata supplies internal workspace build edges when `cargoDependencies`
is enabled. The `cargo-crate` include registers workspace-versioned members by
manifest name. Seikika package fragment references can map to graph nodes through
`builtinConnectors`; add explicit edges for dependencies supplied by the portal.
Private artifacts can participate without pretending to be public npm packages.
The released Actions keep their shared tag. An Action ref and a caller-supplied
CLI version remain two separately testable inputs.

**Author and operator checks.** On a clean checkout, install with the frozen
pnpm lockfile and run `pnpm build` before the planner. Run
`node scripts/release/apply.ts --dry-run` to preview, or apply in a disposable
checkout to inspect the JSON record. Digests include relative names and file
bytes in deterministic order. Missing, empty or symlinked output trees fail.
The initial baseline came from the published 0.3.0 API and CLI crate contents.
A read-only job measures the approved source; the App writer accepts only digest data bound to its own Git revision. A later candidate updates it transactionally. Candidate CI rebuilds and runs
`node scripts/release/apply.ts --check-outputs`. Use reproducibly built directories
when configuring outputs. Investigate a mismatch before approving the candidate.
An empty changeset queue stays idle. A private frontend-only change still needs
a changeset naming the private input.

The planner accepts cycles in release impact. It rejects cycles in publication
prerequisites, unknown nodes, and bumps of an unversioned target. A new registry
or distribution service needs a verifying adapter and independent publisher
authorization. The npm publisher checks its approved tarballs before writing;
the portable publisher retains its Cargo workspace transaction, registry checks and
tag gates. Read-only cross-channel checks poll for upstream availability within a bounded window.
The hosted planner rejects contradictory ordering across indivisible publication jobs.
The native Cargo publisher still uses Cargo's own order within its workspace.
For a new sequence requiring interleaved registry writes, use the library's
publication scheduler with independently authorized writers.

Run the native release tests and workflow simulations in this section. They cover
both graph directions, stable cycles, impossible order cycles, SDK cascades,
changed and unchanged bundle bytes, a real Rust binary in a local npm tarball,
and recovery from partial uploads to a loopback registry. The maintainer release
stage tracks these as the release-dependency-impact and release-host-recovery
testing contracts.


## Keep workflow changes clear of tagging

From the Version Packages merge until its tag exists, hold changes to
`.github/workflows/`. GitHub can reject the release bot's push of an older
workflow revision even when the bot has permission to create tags.
The PR check reads the live version on main. Recheck already-green PRs
before merging workflow edits during a release. A check that finished before
the release started cannot see this window.

If the tag push fails, inspect the publisher's **release-tag** job.
Require the exact approved merge, green main CI, passed installs and a
successful checksum step. Check the remote tag and distribution runs before
manual recovery. Never move an existing tag. If the tag and run exist, use
the [live status command](#follow-a-release-through-delivery) instead of
rerunning the publisher. A push from a maintainer starts distribution itself.

After a manual tag push the live command can report verified recovery
alongside the failed job. It reads the workspace version at the approved
merge, requires a matching lightweight tag, one successful push run with
verified installers and image, and a public stable release. Linked Pages
remains a separate check. Preserve the failed attempt in the retrospective.

## Manual release recovery

Use these steps for an explicitly authorized manual recovery. Check the release and
publishing runs first to avoid duplicating an in-flight release.

1. `version` in the root `Cargo.toml` (`[workspace.package]`) matches the tag you will push.
   Package YAML `version:` fields match that same version (lockstep).
2. `dist plan` (cargo-dist 0.34.0) lists the archives and installers. `.github/workflows/release.yml`
   is dist's output plus hand patches kept by `allow-dirty = ["ci"]` (D98 — do not format it, and
   reapply the patches if you run `dist generate`).
3. Record the reserved kinds' released shape, so the next release can't remove or retype what this
   one ships (`reserved.removed`, `reserved.retyped`, D01M91JBYV2Z4TGTJ6YQ1XVXJ61), and commit it.
   Version Packages does this whenever it changes the Cargo version:

   ```bash
   SEIKIKA_RELEASE=vX.Y.Z cargo test -p seikika-model write_released -- --ignored
   ```

4. Use a clean checkout of the approved main merge with green CI. When main
   has advanced, check out the reviewed merge SHA directly. Confirm that
   both the release tag and its distribution run are absent. Run the
   [assessment preflight](#assessment-preflight) before tagging.

   ```bash
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

5. `.github/workflows/release.yml` builds Linux / macOS / Windows archives, shell and PowerShell
   installers, attestations, and a GitHub Release.
6. In the same run, after the release is announced, the `custom-image` job calls
   `.github/workflows/image.yml`, which builds `ghcr.io/<owner>/seikika:X.Y.Z` from the Linux
   archives. A release made with `GITHUB_TOKEN` starts no other workflow, so the image is not
   built on a `release` event. For a tag released before this job existed, run
   `gh workflow run image.yml -f tag=vX.Y.Z`.
7. The `custom-mise` job [checks the operator install](#install-what-a-consumer-needs) after
   the stable release is announced. Its consumer-action smoke test downloads the tagged
   CLI and connectors on Linux x64 and ARM64, then runs the ratchet and builds a static
   repo portal. The scheduled and manual runs use the starter's pinned version.

For manual recovery, run the **image rehearsal** workflow against the release commit before tagging. The automatic path calls it directly. It builds
both Linux release archives with cargo-dist, verifies checksums, and builds the amd64 and
arm64 images. It loads each architecture from the exported OCI archive, runs the CLI, checks its version, and starts OpenFGA and the bundled stdio connectors with networking disabled. It then deploys the amd64
image over the latest release's image on one database and goes back, which must need no approval. The same
archive staging script runs in the release workflow.

Verify an artifact with `gh attestation verify <file> --repo <owner>/seikika`.

### Resume GitHub Release hosting

If a tagged **Release** run built every target and failed at **Create GitHub Release**,
dispatch **Release** from `main` with `resume_run` set to that run ID. Keep the original
tag and workflow artifacts. The recovery checks that the tag still identifies the
build commit and that the root Cargo manifest is unchanged. It downloads the original
artifacts and checks the cargo-dist manifest. It waits for a newly created draft to
appear, then uploads missing assets in batches. On a GitHub upload rate limit it
waits before reading the draft again and retries only missing assets. After the
retry budget is exhausted, wait the reported cooldown before rerunning the
recovery job. It compares GitHub's SHA-256
digest for every asset. A conflicting digest stops publication.

The same run builds the image and tests the installers from the original revision.
After host recovery succeeds, Pages starts on main with the recovery run ID
and original release revision. It checks the failed tagged run, host recovery
and [installer results](#publish-stable-and-next-documentation) before it
chooses Stable.

## Verify public container access

The image workflow pushes and attests the release tag. GHCR initially makes a new image
package private, even when the source repository is public. To enable anonymous pulls,
approve the visibility change with the organization owner and review the package's existing
versions. Making the package public exposes its published versions and is permanent.

1. If **Public** is disabled in the package settings, an organization owner can allow it
   under **Package Creation** in the organization settings. This permission applies to the
   organization. [Seikika organization package settings](https://github.com/organizations/seikika/settings/packages)
2. In the `seikika` container's **Package settings**, open **Danger Zone → Change visibility**,
   select **Public**, and confirm. The existing release tag then becomes publicly pullable.
   [Seikika container package settings](https://github.com/orgs/seikika/packages/container/seikika/settings)
3. Run `docker manifest inspect` with an empty Docker config. Check that the index lists
   `linux/amd64` and `linux/arm64`.

   ```bash
   DOCKER_CONFIG="$(mktemp -d)" docker manifest inspect ghcr.io/seikika/seikika:0.7.0
   ```

The same run pushes and attests the Helm chart as `ghcr.io/<owner>/charts/seikika`. It is a package of its own, so
its first version is private too. Repeat steps 1 and 2 for it, then check it without credentials:

```bash
HELM_REGISTRY_CONFIG="$(mktemp)" helm show chart oci://ghcr.io/seikika/charts/seikika --version X.Y.Z
```

When the organization keeps the package private, give approved teams and Actions repositories
read access. For Docker outside Actions, use a classic personal access token with `read:packages`
from an account that can read the package. [Authenticate to GHCR](https://docs.github.com/en/packages/working-with-a-github-packages-registry/working-with-the-container-registry#authenticating-to-the-container-registry)

Public operators can [install the CLI and connectors with mise](#install-what-a-consumer-needs)
or build the image locally from the release archives.

### Build a release image locally

Use Bash with Git, an authenticated GitHub CLI, `sha256sum`, and `tar` with xz support.
Use Docker Buildx with Linux containers on amd64 or arm64. The release's staging script
downloads and verifies the public release binaries. The tagged Dockerfile assembles them
into a local image.

```bash
tag=v0.7.0
work=$(mktemp -d)
git clone --depth 1 --branch "$tag" https://github.com/seikika/seikika.git "$work/source"
GITHUB_REPOSITORY=seikika/seikika bash "$work/source/scripts/stage-image-archives.sh" \
  "$work/archives" "$work/source/image" "$tag"
docker buildx build --load --tag "seikika:${tag#v}" "$work/source/image"
docker run --rm --network none "seikika:${tag#v}" --version
```

Use `seikika:0.7.0` as the local base image for your portal.

## Rust crates on crates.io

The workspace publishes the CLI, connectors, SDK, and their Rust libraries in lockstep.
The version applicator updates exact workspace
dependency pins along with the workspace version. Refresh `Cargo.lock` with
`cargo update --workspace` when preparing a version by hand.

Verify the archives and build the standalone connector scaffold against the packaged SDK
from the release commit. CI and the publishing workflow both run these checks.

```bash
pnpm install --frozen-lockfile
pnpm build
mapfile -t unpublished < <(cargo metadata --no-deps --format-version 1 --locked |
  jq -r '.packages[] | select(.publish == []) | .name')
cargo package --workspace --locked --allow-dirty "${unpublished[@]/#/--exclude=}"
python3 scripts/check-crates-release.py sdk target/package
```

Workspace members with `publish = false`, including `seikika-org` and
`seikika-org-wasm`, are left out of packaging. A published crate may use them only
as path-only dev-dependencies, which Cargo strips from the archive.

Cargo includes the generated portal and report assets in the crates that embed them.
The packaging command needs `--allow-dirty` because those files are Git-ignored.
Start from a clean release checkout. Released Rust crates already contain the assets and build
without frontend tooling.

The protected workflow publishes existing crate names with GitHub OIDC. When the
plan includes a new name, crates.io requires an owner for its first upload.
The publish job uploads existing crates that can publish independently of the
first uploads, lists those that still depend on them, and stops before registry
smoke tests and tagging. Review the first-upload list and confirm the owner has
a crates.io token with permission to publish new crates before merging the
version PR. npm publishes independently and may complete during this pause.
Keep the trusted-publishing requirement enabled on existing crates.

Reserve a new crate's name before the Version Packages merge, so the release publishes
it with OIDC and doesn't stop. The #553 release stopped for two first uploads.

1. From an empty directory, publish version `0.0.0` under the crate's name with the
   workspace license and repository. Give it a README that says it has no API and
   links to the crate's source. Use an owner's token with the `publish-new` scope.
2. Register the crate's trusted publisher on its crates.io settings page, or through the
   API with a token that has the `trusted-publishing` scope: `seikika/seikika`,
   `publish-crates.yml`, `crates-io-publish`.
3. Yank `0.0.0` on the crates.io website so that no resolver picks it.

The plan then lists the crate as pending rather than as a first upload. Before merging
the version PR, check that every publishable member is in the index and has that publisher.
crates.io lists publishers only for a signed-in owner of the crate, so set `CRATES_IO_TOKEN`
to an owner's token with the `trusted-publishing` scope first:

```bash
cargo metadata --no-deps --format-version 1 --locked |
  jq -r '.packages[] | select(.publish != []) | .name' |
  while read -r crate; do
    : "${CRATES_IO_TOKEN:?set it to a token of an owner}"
    configs=$(curl -fsS -A seikika-release-check \
      -H "Authorization: $CRATES_IO_TOKEN" \
      "https://crates.io/api/v1/trusted_publishing/github_configs?crate=$crate" |
      jq '[.github_configs[]? | select(.repository_owner == "seikika" and
        .repository_name == "seikika" and .workflow_filename == "publish-crates.yml" and
        .environment == "crates-io-publish")] | length')
    echo "$crate ${configs:-unknown: crates.io refused the request}"
  done
```

Without a token the command stops before the first crate. A crate that prints `0` still
needs a first upload or a publisher.

To recover a failed release after a workflow fix, dispatch **Publish Rust crates** on
`main` with `resume_run` set to the original failed main-push run ID. The gate checks
the merged Version Packages PR, green main CI, successful archive verification and
image rehearsal, and the current Cargo version. It restores that run’s embedded UI
artifact and crate checksum inventory, then packages its reviewed commit and
compares every archive with the original inventory. Run with `publish=false`
for a rehearsal, or `publish=true` to resume publication and tagging. Both
original artifacts must still be available. A plain manual dispatch selects the
current main checkout.

For each first upload, check out the original release SHA, download that run’s
`embedded-ui` artifact into `crates/`, and download its `crate-release-checksums`
artifact. Run the archive and SDK checks above using those restored assets. Once
the exact dependencies are in the registry, confirm the first upload against the
recorded checksum before publishing with an authorized owner account:

```bash
crate=seikika-connector-tokei
version=0.6.0
cargo publish --dry-run --registry crates-io --locked --allow-dirty --no-verify --package "$crate" &&
grep -F "  $crate-$version.crate" crate-release-checksums.sha256 |
  (cd target/package && sha256sum --check -) &&
cargo publish --registry crates-io --locked --allow-dirty --no-verify --package "$crate"
```

For 0.6.0, wait for the initial trusted-publisher run to publish the existing
dependencies of `seikika-connect-core`. Publish that crate first and then
resume the original run so it can publish `seikika-connect` and the other
deferred existing crates. Once `seikika-connect` is visible in the index,
publish `seikika-meta-signals` and `seikika-connector-tokei` in either order.

Then dispatch with the same original `resume_run` and `publish=true`. Published
versions must match the rebuilt archive checksums. A mismatch stops recovery.
After the first publish, register a GitHub Actions trusted publisher for each public crate.
Use repository owner and name `seikika/seikika`, workflow filename `publish-crates.yml`,
and environment `crates-io-publish`. In GitHub, restrict that environment to the `main`
branch. Version Packages merges publish with OIDC. A maintainer can dispatch
**Publish Rust crates** from `main` with `publish=true` to publish the current checkout.
The default dispatch verifies the archives and downstream SDK without publishing.

Wait for the publish run's **registry-smoke** jobs to pass before tagging the release.
They install the exact published version with its lockfiles in fresh Cargo directories on
all five release targets. They validate the reference portal, check workspace connector
conformance, and start the other installed connectors. Linux x86-64 also runs the portal's
authorization suite and the GitHub, git-files, and SCIM integration smoke test. A successful
upload records GitHub OIDC in the publish job summary. A rerun of an already published
version repeats the smoke tests without uploading another version.

**Crates.io smoke tests** also runs every Monday and on manual dispatch. It resolves the
latest stable, non-yanked CLI release once, then tests that exact version across all release
targets with both locked and fresh dependency resolution. Check the failed platform and
resolution mode in Actions if the scheduled run fails.

Use Python 3.13 and the release's pinned Rust toolchain to reproduce the
portable checks locally. Run the script and fixtures from the tag you are testing.

```bash
git worktree add --detach ../seikika-smoke-v0.5.0 v0.5.0
cd ../seikika-smoke-v0.5.0
python3 scripts/check-crates-release.py install 0.5.0
python3 scripts/check-crates-release.py install 0.5.0 --resolution fresh
```

The GitHub Release and installer artifacts are built by cargo-dist from the version tag.
See [the crates.io decision](decisions/D01M8BEC7ZX7TFBTSC47W1XQVV4.md) and the
[registry's Trusted Publishing documentation](https://crates.io/docs/trusted-publishing).

## Docs and GitHub Pages

The docs build uses `https://seikika.com/` as its canonical URL. In the
`seikika/seikika` repository's Pages settings, select **GitHub Actions**, set
`seikika.com` as the custom domain, and enforce HTTPS once GitHub issues the certificate.
Verify the domain in the organization's Pages settings and point its apex DNS records
at GitHub Pages. See the [GitHub Pages custom-domain instructions](https://docs.github.com/en/pages/configuring-a-custom-domain-for-your-github-pages-site/managing-a-custom-domain-for-your-github-pages-site).

## Python connector SDK

Add `"seikika-connector": patch` (or `minor` or `major`) to a changeset. Add `"@seikika/connector"` too when both runtimes change. Review each SDK manifest and changelog in the generated Version Packages PR.

Before the first PyPI release, a project owner registers a pending Trusted Publisher for project `seikika-connector` using repository `seikika/seikika`, workflow `publish-pypi.yml`, and environment `pypi-publish`. Restrict that GitHub environment to `main`. For an existing project, add the same publisher in its Publishing settings. [PyPI Trusted Publishing](https://docs.pypi.org/trusted-publishers/creating-a-project-through-oidc/)

Manually dispatch **Publish Python connector SDK** to rehearse the build and download `python-distributions`. On an approved version bump, the build job produces a source archive and a wheel from that archive and tests the installed wheel. The protected job downloads those files, obtains a short-lived OIDC credential and uploads them using the pinned uv release. The registry smoke job installs that exact version in a fresh environment. Retry failed jobs on the original run to reuse the tested files. uv checks existing filenames and hashes before uploading missing files.

To rehearse the build locally, start with an empty output directory.

```sh
out=$(mktemp -d)
uv build --out-dir "$out" extensions/connectors/python
uv publish --dry-run --trusted-publishing never "$out"/*
```

## Public npm packages

The [npm package catalog](../npm/site/src/content/docs/authors/npm.mdx) lists the packages
distributed from the PNPM workspace. Their versions live in their package manifests.
### Public frontend packages

The UI kit and Astro report integration share a consumer test. The frontend CI job checks the catalog, packs both packages and builds a report using their public imports.

### Publish a reviewed npm version

The Version Packages PR selects npm versions that advance against its merge base
and uses the clean Astro rehearsal below before merge. A report-only release uses
the candidate report tarball and the exact published UI version. The
`npm-candidate` job is part of `merge-readiness` and skips packing for
portable-only candidates.

A Version Packages merge starts **Publish npm packages** for changed manifest versions.
A manual dispatch from `main` with `publish=true` selects all three manifest versions. The workflow
checks and packs the workspace with pnpm, then installs the release in a clean Astro project.
It uses tarballs for the packages selected for publication and exact registry versions for
unchanged packages. It publishes the UI before the Astro integration using
npm Trusted Publishing and checks the registry integrity against each selected tarball, including on retries. Wait for the
**registry-smoke** job to pass. It installs the exact versions from npm, checks their
signed provenance against this repository's publish workflow, and builds an Astro report
and a page using the UI exports. Dispatch with `publish=false` to run the tarball checks
and download the `npm-packages` artifact. See [the publishing decision](decisions/D01M8BBPE4KN9NF9E9K3F9ZEE4Q.md).

For the first version of a new package name, publish the tarball from the pack job with
`npm publish <tarball> --access public --ignore-scripts` while signed in as an npm maintainer.
For the connector SDK, bootstrap the **0.1.0** tarball from a verification-only dispatch on main before merging its first Version Packages PR. Configure the trusted publisher so the planned **0.2.0** release can carry signed provenance. Publish `@seikika/ui` before `@seikika/astro-report`. For each package, add a GitHub Actions
trusted publisher with organization `seikika`, repository `seikika`, workflow filename
`publish-npm.yml`, and environment `npm-publish`. Enable direct publishing. With npm's CLI,
run the following for each package while signed in as its maintainer.

```bash
npm trust github @seikika/connector --repo seikika/seikika --file publish-npm.yml --env npm-publish --allow-publish
npm trust github @seikika/ui --repo seikika/seikika --file publish-npm.yml --env npm-publish --allow-publish
npm trust github @seikika/astro-report --repo seikika/seikika --file publish-npm.yml --env npm-publish --allow-publish
```

**npm registry smoke tests** checks the UI and report packages every Monday. Publishing the connector SDK adds its exact version to the registry smoke. A manual dispatch can also supply its version or `latest`. It uses a fresh install to detect registry, dependency, and build
regressions. Use Node 24 and npm 11 to repeat the published package check locally.

```sh
node scripts/check-npm-release.mjs registry latest latest latest
```

The `npm-publish` environment permits only the `main` branch. Publish a new version through
the workflow within two days after adding each trusted publisher, then verify the package
version and provenance in the npm registry. [npm trusted publishing documentation](https://docs.npmjs.com/trusted-publishers/)

## Install what a consumer needs

Mise installs each app from the platform-specific cargo-dist archive. An operator installs the
CLI and the `seikika-connector-<name>` binaries named by the portal's `builtin:<name>` packages.
The [install guide](../npm/site/src/content/docs/start/install.mdx) shows the CLI and optional connector
entries. The [starter config](../examples/repo-portal-starter/mise.example.toml) pins the CLI,
its Workspace, Runner, and Assessments connectors, and `seikika-meta-signals` to the same release.
The default `meta-scoring` package selected by `seikika init` runs `seikika-meta-signals`.

When updating the recommended operator version, update the starter pins and the matching
examples in the public docs. Every portal also runs the core's reserved `seikika-assessments`
connector, split from the workspace connector by
[workspace-debundling.md](design/workspace-debundling.md), so a pin past 0.6.0 also needs
`seikika-connector-assessments` in the starter config and in `APPS` in `scripts/check-mise.py`.
After cargo-dist announces a stable release, it calls the
[mise workflow](../.github/workflows/mise.yml) for that tag. The workflow installs the starter
tools on Linux, checks connector discovery, runs onboarding and checks the report baseline.
It resolves the release assets for all five targets with `mise lock`.
The weekly workflow run repeats the install for the version pinned in the starter.

To repeat the check locally for a published tag, run the following from the repository root.

```sh
mise exec -- python3 scripts/check-mise.py release v0.10.0
```

`scripts/install-release.sh` unpacks `seikika`,
`seikika-connector-assessments`, `seikika-connector-federation`, `seikika-connector-runner`,
`seikika-meta-signals` and `seikika-connector-tokei` into one directory after checking each
`.sha256` (skipping an app the release predates), for a checkout that already exists (the same layout as
`actions/report/install.sh`). Versions through 0.16 also require `seikika-connector-workspace`.

In CI, set `seikika-version: "0.10.0"` on `seikika/seikika/actions/report` so the action
downloads checksum-verified binaries instead of compiling.

## Public vs private (required for external consumers)

`uses: seikika/seikika/...` and unauthenticated release downloads only work when this
repository is **public**. A consumer's default `GITHUB_TOKEN` cannot resolve a private action
repo (`repository not found`) and cannot download private release assets.

**Human step (preferred for RTBuddy and other external customers):** GitHub →
`seikika/seikika` → **Settings → General → Danger Zone → Change repository visibility → Public**.

**Workaround if it must stay private:** each consumer repository needs a PAT (or fine-scoped
GitHub App token) with `contents: read` on `seikika/seikika`, stored as a secret
(e.g. `SEIKIKA_READ_TOKEN`), then:

```yaml
- uses: actions/checkout@v4
- uses: seikika/seikika/actions/report@v0.10.0
  with:
    seikika-version: "0.10.0"
  env:
    GH_TOKEN: ${{ secrets.SEIKIKA_READ_TOKEN }}   # install.sh / gh release download
```

Also grant that token (or add the consumer as a collaborator) so GitHub can resolve the `uses:`
line — otherwise the workflow fails before any step runs.

## After the first tag

- Point consumers at the tag, not at `cargo build`.
- Homebrew and aqua registry entries for the CLI are still deferred.
- cargo-binstall metadata lives on each distable crate's `Cargo.toml`.


## Assessment preflight

Build the generated candidate with tags available and use the same connectors
as CI. Inspect [demand](design/assurance.md#how-to-inspect-the-work) before
assigning expensive reviews. The plan is advisory. The release gate still
checks invalid records and every stale review in the complete queue.

```bash
pnpm install --frozen-lockfile
pnpm build
cargo build --locked
previous=$(git describe --tags --match 'v[0-9]*' --abbrev=0 HEAD^)
python3 -B verification/guide inspect --phase release --base "$previous" > /tmp/inspection.json
target/debug/seikika assess check .seikika --skip runner,github-actions --queue --limit 20000 -o json > /tmp/release-work.json
python3 -B scripts/retrospectives/freshness.py /tmp/release-work.json
```

One transitional exception applies to crate design. If the only semantic
manifest change is the package homepage or documentation URL and both
source hashes reproduce against identical Rust files with an unchanged
rubric, preserve the stale record and its verdict. Review the links under
the documentation standards. The latest tag may already include those links.
Search up to 32 first-parent changes of that manifest at or before the tag
for the exact recorded fingerprint. Use a full checkout with history.
Missing evidence, changed criteria and any
other stale input still require reinspection. No record is repinned.

Resolve the listed assessments and have a different reviewer review the refreshed judgments before
tagging. For a high-risk pull request, apply `require-fresh-assessments` to run the strict check
in CI. Adding or removing that label re-runs ci on the head commit; other labels don't start
or cancel it.

## Verify the portable data handoff

On Linux x86-64, build the candidate with the embedded UI and run the
[compatibility matrix](design/data-maintenance.md#before-a-release) from
the checkout root. Python 3.11 or later, SQLite with JSON support,
`curl` and GNU tar with xz support are required. Use a temporary directory
outside the checkout for downloads.

```sh
python3 -B scripts/data_release.py matrix
```

The command downloads the first observation and dataset readers into a
private temporary directory. It checks the pinned archive digests before
extracting either executable. Retain the first readers when adding new
ones. Compare both export directions, independent Python and SQL results,
preserved packets, refusal of unknown requirements and rollback. If a
reader is unavailable, stop the release check. Substituting the checkout
CLI can conceal a regression.

For each Version Packages PR, record the following in the release review.

| Evidence | Required result |
| --- | --- |
| `rust-rehearsals` in [CI](../.github/workflows/ci.yml) | The matrix ran with distinct executables. The synthetic Actions artifact produced both expected verdicts and a changed pin stopped before scoring. |
| [Pages build](../npm/site/scripts/build-docs-channels.mjs) | Once Stable passes 0.14, the release candidate must also exchange data with the installed Stable CLI. Keep both directions green before changing producers. |
| Self-portal measurements | Inspect the completed job's raw log using the [cost check](research-log/2026-12-18-data-cost.md). Investigate a repeated capture or a missing receipt. Keep private logs outside the repository. |
| Release-triggered Pages run | With CLI 0.15 or later and Runner, the installed CLI must pass the SQL, signing, refresh and historical reader checks. Check the release revision and the `verify-guides` job after publication. |

To repeat the last check with Node 24, use the digest from the corresponding
Pages build (`guides` output). A digest from a different build can differ
even when the release version matches.

```sh
node npm/site/scripts/data-deployment.mjs live "${EXPECTED:?supply the approved guides digest}"
```

A mismatch can indicate a stale edge, an unexpected release or missing
pages. Compare `/docs-release.json` with the approved release and inspect
the affected routes before retrying. A successful upload alone leaves
delivery unverified. Reconcile it with the release ledger below.

## Follow a release through delivery

Use the merged Version Packages PR number from the release you are operating.
With Node 24 and authenticated GitHub read access, run this from the checkout.

```sh
node scripts/retrospectives/status.mts 691 b7d665056080
```

The second argument is the **expected** serving policy from the reviewed
Cloudflare build. Omit it to inspect distribution alone. Behind an environment
proxy, use Node's `--use-env-proxy` option. The live command never changes a
review or archive. It exits nonzero for a missing or unverified selected lane,
or an unsuccessful requested demo probe. It shows job conclusions and source
runs, including cancellations and skipped dependencies. A successful guest
probe checks the policy suffix and Seikika's own child scorecards. Verify the
specific Worker and image separately using the [rollout guide](../examples/cloudflare-containers/README.md#verify-a-rollout).

The 0.12.1 rehearsal verified all five delivery lanes and the guest snapshot.
Replaying the three registry attempts identified exactly two capacity
cancellations and no retry for the successful attempt.

* **Runner capacity.** Main CI and the Rust publisher ask trusted main to
  inspect one cancelled embedded UI or registry job. Each attempt of that
  check must have no runner, no steps and GitHub's hosted-runner acquisition
  error. Its siblings must pass. The Windows integration job waits for the
  install matrix, and merge readiness waits for the failed CI check.
  Each affected check gets at most two retries, including manual retries.
  An earlier publication gate failure does not spend an install retry.
  The publisher allows three minutes for CI recovery to start. It still
  requires green CI on the approved merge. Inspect the original run after
  recovery. Stop for investigation on exhausted retries, failed tests,
  missing evidence or operator cancellation.
* **npm.** After each accepted upload, poll the exact version for up to ten
  minutes. Every positive read must match the approved package and digest.
  A conflict stops publication. On timeout check the registry and re-run the
  original publish job only after reconciling its accepted writes.
* **Documentation.** A main Pages build alone cannot establish promotion.
  Verify the Stable run tied to the release after installer verification.

## Review each release

Every merged same-repository Version Packages PR since #271 needs an account,
including partial or failed publications. Release maintainers own the review.
The merge and daily audit compare GitHub's independent authorization roster
with observed attempts and evaluate [release learning](../verification/standards/release-learning.yaml).
An overdue account blocks the next Version Packages PR.
The job saves a release ledger even when the review is overdue. Check its
revision and time against live GitHub, registry and demo evidence before
reporting status. Historical unknowns remain unknown.

Run these commands from the checkout with Node 24 and authenticated GitHub
read access. Set the number to the actual merged PR.

```sh
npm ci --prefix openclausespec/independent --ignore-scripts --no-audit --no-fund
node scripts/retrospectives/github.mts
node scripts/retrospectives/audit.mts --ledger /tmp/release-ledger.json
number=686
node scripts/retrospectives/audit.mts --request "$number" > /tmp/account.json
```

Open the linked runs. Record reviewer, UTC review date, interventions and
delivery impact, the owner's next action, and whether the previous action
helped. Cite the relevant run IDs. Describe failed verification explicitly.
A complete account is a statement of learning, not a release approval.
Review the prose in the PR. A machine can detect absent evidence, but only
a reviewer can judge whether an explanation is defensible.

After publication has settled, preserve the measured evidence and account
in a reviewed PR. Refuse to overwrite an existing archive.

```sh
(
  set -euC
  dir=.seikika/release-retrospectives
  jq -e --arg id "seikika/seikika/$number" '
    select(.data.id == $id) | .data |
    {revision, runs: .delivery.runs, lanes: .delivery.lanes}
  ' "$dir/attempts.ndjson" > "$dir/archive/$number.json"
  cat /tmp/account.json > "$dir/reviews/$number.json"
)
node scripts/retrospectives/github.mts
node scripts/retrospectives/audit.mts
```

The deadline is the end of the second weekday UTC after observed completion,
provisionally after merge for unfinished releases. Late stays late. Missing
roster entries, duplicate observations and broken bindings cannot pass.
If a later recovery supersedes archived evidence, preserve the original in
Git, collect the revised evidence without that archive and review again.
The ledger distinguishes elapsed candidate time, verified distribution,
npm and stable documentation. It cannot measure active operator time.


## Publish Stable and Next documentation

The Pages workflow builds both channels from the same checkout. Stable keeps the public documentation routes. Next uses `/next/`, its own Pagefind index, and `noindex`. The scheduled build also discovers releases published outside the release workflow.

On a stable tag, the release plan starts Pages while distribution builds
the archives. Pages measures the checkout, prepares the guide examples and
WebAssembly, builds Storybook and installs Chromium. Rust coverage runs all
six instrumented suites, at most two at a time. Each crate has its own
fresh profiles. The report keeps the original crate order.

Before selecting Stable, the linked build waits up to 15 minutes for the
[installer checks](../scripts/retrospectives/installers.mts) on the requested
release. The mise install and both Linux consumer jobs must pass. Pages then
resolves the live inventory, checks the release revision and builds both
editions. The browser checks and live guide digest still apply.

If distribution stalls, inspect the linked release and Pages runs. After
the installers pass, retry a timed-out Pages build on the same main revision.
If main advanced, check for a newer linked build first. When none exists,
dispatch Pages on current main with the same `release_run` and `release_sha`.
Keep the original failure in the retrospective. An ordinary scheduled or
push deployment cannot establish delivery for a linked release.

Stable reads the newest published, non-prerelease GitHub release that contains the starter CLI and connectors. A binary counts when every supported platform has an uploaded archive and checksum. A git-distributed standards package counts when its manifest exists at the released tree. The documentation installs the published CLI to generate the CLI and MCP reference, and reads package parameters and schema links at that release's commit. Next uses the checkout's CLI and commit for its references.

An article can declare a requirement in its front matter:

```yaml
availability:
  requires: [port-federation]
```

The connector and package directories infer requirements for their pages. The named Port and Backstage groups additionally require the corresponding connector, surface, and standards package in the same release. Shared MDX pages can wrap a section in `AvailableDocs` with the same requirement. Add a named group when a workflow needs several artifacts together. A capability's first supporting release supplies the displayed “Available since” version.

The repository includes a bootstrap release inventory for local documentation work. To refresh it from public releases, fetch tags and run `mise run docs:release-inventory`. It writes `npm/site/.generated/published-releases.json`, which Git ignores and local builds read first. Delete that file to return to the bootstrap inventory, or add `npm/site/src/data/published-releases.json` to the command to update the bootstrap inventory itself. Pages generates a fresh inventory into its runner directory and uses that file for the deploy. No edit to an article or the bootstrap inventory is required to promote a newly released capability. Standalone `astro dev` shows the Next content from the checkout. `mise run build:docs` exercises the published install and assembles both static builds.

## Release time and evidence

Aim for one release authorization, no operator recovery on a healthy release,
all selected registry uploads within 30 minutes of merge, and verified
distribution and linked Stable docs within 45 minutes. Never skip a check to
meet the clock. [The 0.15 audit](research-log/2026-12-19-release-checks.md)
lists the checks, the job timings and the limits of that comparison.

For 0.22, also compare acceptance and installation times with 0.21.
From the release account, take the first main push runs for CI and
Publish Rust crates at the merge commit. Check their event and SHA.
Save both complete job lists with the release evidence.

```sh
for run in "$CI_RUN" "$RUST_RUN"; do
  gh api "repos/seikika/seikika/actions/runs/$run/attempts/1/jobs?per_page=100" > "jobs-$run.json"
done
node benchmark/release-verification.mts "$MERGE_SHA" "jobs-$CI_RUN.json" "jobs-$RUST_RUN.json"
```

The [registered comparison](../benchmark/proposals.json) allows 20 minutes
for both acceptance jobs together, 15 minutes for all locked installs through
Windows integration and 8,087 combined runner seconds. The 0.21 runs
[CI](https://github.com/seikika/seikika/actions/runs/52916772635) and
[Rust](https://github.com/seikika/seikika/actions/runs/52916772803)
took 24m59s, 16m53s and 5,991 runner seconds. Elapsed time includes waits.
Runner seconds sum job durations across hosts. Report missing evidence,
retries and other bottlenecks separately. A faster stage alone cannot
establish that the release met its goals.

Once a minor release is published, run `node scripts/release/doc-pins.ts OLD NEW`
with the version the examples name and the **published** one, such as
`0.14.0 0.15.0`. Until then, the Version Packages pull request for the next
minor fails its Pages check. Review the list, rerun with `--write`, inspect
every diff and test the examples with the published binaries, including any
test count a page quotes. Preserve history, minimum versions and other projects' pins.
The release writer never rewrites the examples.

If a portable version never ships and recovery is closed, replace its install
link in the root changelog with a paragraph starting `**No portable release.** `.
Link the review and name the version readers can install. The docs check
skips a minor only when every entry for it starts with that notice. A shipped
patch restores the usual limit. Never mark a delayed or pending run this way.

Wait for the Version Packages run on the candidate's parent before approval.
On a portable bump, read-only workers prepare five sets of archives from the
writer's commit. Verify the candidate PR's projected Stable navigation along
with the installed Stable and Next editions. The preview never ships.
Record preparation time separately from merge-to-delivery time.

Only the canonical main push can supply prepared files. The merge must
have the exact candidate as its second parent, with the same tree and
first parent. A missing eligible run or expired artifact takes the cold
build path. An inconsistent receipt or checksum stops the job. Inspect
the run and artifact IDs in the restore step. The tagged job verifies
and attests the resulting bytes. The two Linux sets also feed the image
rehearsal. Four Windows workers install the CLI, its portal tools,
stdio connectors and SCIM in separate clean Cargo homes. Intel Mac
uses two clean installs, one for the CLI and portal tools and one for
the independent connectors. Apple silicon and both Linux workers each
install the full set. A final Windows job exercises the CLI and portal
tools together. It downloads both sets from
the same run with the same dependency resolution and verifies their digests.
All nine installation jobs and the Windows integration must pass before
tagging. If dispatch loses its response, inspect the tag and
the existing Release runs before retrying. Only explicit throttling permits
an automatic second send.

After the release, inspect `goals` in `node scripts/retrospectives/status.mts NUMBER`.
The clock uses the last successful selected publisher and the last required
verification. Missing evidence stays unconfirmed. Verify human actions and
approvals against run history, including replacement workflows. The audit
ledger includes blank forms under `pending`. Refresh the observation before
signing a review. A form or a green workflow cannot stand in for a retrospective.
