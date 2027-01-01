# Infrastructure portals on GitLab CE

Would GitLab allow the same releases you would approve from the portal? Fourteen projects publish Seikika reports as GitLab job artifacts. Each project has an immutable candidate revision and a release branch. A separate standards project owns the pinned CI definition, the package and the observer's receipts. The harness attempts each merge, checks the GitLab response and compares the job's scorecards with an independently started Seikika server. It then builds and serves three organization portals and one fleet portal.

## Fixture matrix

The organizations are fictional. Their sizes describe different ownership and service arrangements. The test exercises the stacks listed here. It does not simulate thousands of employees.

| Organization | Stack and framework | Target and distinguishing condition |
| --- | --- | --- |
| Studio, four engineers sharing one AWS estate | studio-archive, Terraform | S3 archive with ownership and version history. Read original bytes after overwrite. |
| Studio | studio-logs, CloudFormation | Unrestricted release ref, untagged bucket and lost overwrite sample. Live configuration matches its deficient declaration. |
| Regional, 60 engineers split across finance, networking and operations | regional-ledger, OpenTofu | Versioned S3 ledger. The test changes the owner's tag after apply. |
| Regional | regional-edge, Helm | Render a chart, exercise Kubernetes server-side dry run, apply and read the ConfigMap. |
| Regional | regional-host, Ansible | Check-mode diff, apply, edit the managed host outside Ansible, then detect the changed region. |
| Regional | regional-puppet, Puppet | No-op catalog, apply to an isolated host and verify file owner metadata, content and mode. |
| Global, 1,200 engineers with delegated platform and service teams | global-backup, AWS CDK | Synthesize a bootstrapless stack. Moto accepts the change set but its CloudFormation path leaves the bucket unversioned. The live read and overwrite exercise catch this discrepancy. |
| Global | global-config, Pulumi YAML | Native Kubernetes provider preview and update, followed by an independent ConfigMap read. |
| Global | global-blob, Bicep / ARM | Compile a native template. Map its container properties to Azurite data-plane calls and read them back. ARM what-if and version recovery remain unknown. |
| Global | global-overlay, Kustomize | Valid Kubernetes overlay with missing ownership and an unrestricted release ref. |
| Global | global-composition, Crossplane | Admit a Composition against the upstream CRD. The lab has no managed-resource provider for this composition, so external convergence remains unknown. |
| Global | global-module, Terragrunt / OpenTofu | Provide the endpoint through a Terragrunt unit and run native OpenTofu planning and application. Verify versioned S3 behavior. |
| Global | global-chef, Chef Infra recipe | Use the Cinc distribution's why-run and apply commands in a disposable host. Read file contents and mode. |
| Global | global-salt, Salt | Run a local state with test mode, apply the state, then read file contents and mode. |

Every candidate includes its own always-green CI definition. The scorecard gate still comes from the standards project at a pinned Git commit. The job ignores the candidate checkout, checks the digest of the policy archive, fetches protected-project observations for the project ID and commit, and uses Seikika's strict baseline comparison. The gold floor in this lab is a test choice. The package defaults to bronze for new targets.

## Run the acceptance test

Use Linux x86-64, Python 3.12, Git, Docker, OpenSSL, Node, and matching Seikika CLI and runner connector binaries. The services bind to loopback. Use a disposable GitLab CE instance and runner. The script creates private test groups, projects, packages, jobs and merge requests there. Keep the environment file with its test admin credential outside the checkout. The organization and project reports contain a small synthetic inventory and scrubbed observations.

The verified tool versions are Terraform 1.12.2, OpenTofu 1.9.1, Terragrunt 0.77.22, the AWS provider 5.99.1, Pulumi 3.166.0 with kubernetes 4.22.1, Helm 3.17.3, Bicep 0.35.1, kubectl 1.32 and Kubernetes envtest 1.32.0 (kube-apiserver and etcd). Put these executables on PATH. A normal Terraform or OpenTofu registry install works, or configure a filesystem mirror for both registry hostnames. The Crossplane CRD has a checked SHA-256 in the runner. The container controls use Puppet 7.20.0, Cinc 19.4.46, Salt 3006.0 and Azurite 3.35.0. The Cinc test image supplies Ubuntu's runtime libraries for the upstream Cinc distribution.

From the Seikika checkout root, build the CLI and runner following the repository build instructions. Install the lab dependencies and start the local GitLab harness. Choose a new output directory for each fresh run.

```sh
python3.12 -m venv /tmp/seikika-iac-venv
. /tmp/seikika-iac-venv/bin/activate
pip install -r examples/infrastructure/integration/requirements.txt
export PATH="$PWD/target/debug:$PATH"
pulumi plugin install resource kubernetes 4.22.1
docker build -t seikika-iac-cinc:19.4.46 - < examples/infrastructure/integration/Cinc.Dockerfile
curl -fsSL https://raw.githubusercontent.com/crossplane/crossplane/v1.19.1/cluster/crds/apiextensions.crossplane.io_compositions.yaml \
  -o /tmp/seikika-iac-composition.yaml
export GITLAB_NAME=seikika-iac GITLAB_PORT=8932 GITLAB_HARNESS_DIR=/tmp/seikika-iac-gitlab
scripts/gitlab/harness.sh up >/dev/null
docker exec "$GITLAB_NAME-runner" sh -c 'install -m755 /seikika/bin/seikika /seikika/bin/seikika-connector-runner /usr/local/bin/ && apt-get update -qq && apt-get install -y python3'
python examples/infrastructure/integration/run.py \
  --gitlab-env "$GITLAB_HARNESS_DIR/env" --crossplane-crd /tmp/seikika-iac-composition.yaml \
  --out /tmp/seikika-iac-results
```

Open `fleet/public/index.html` in the result directory. Each project has its own `public/report.json` and `verdict.json`. The result directory also contains `results.json` with the project, commit, pipeline, job, merge response and both levels. Use the same command with `--verify-existing` to re-read the retained GitLab jobs and serve their portals again while the observations are current. The cloud APIs and isolated host containers stop when the probes end. When you finish inspecting the GitLab jobs, `scripts/gitlab/harness.sh down` removes that disposable instance.

For a second promotion check, install OPA 1.4.2 and run the commands below against the retained GitLab instance. This deploys the merged Terraform source into a fresh Moto target. The refused CloudFormation change must be absent from its release branch. The harness first submits the creation plan with the protection inventory missing. OPA must refuse it, and the fresh target must stay empty. The same plan, identified by SHA-256, is then submitted with the correct inventory and applied on explicit approval. A proposed destruction follows the same path, must produce a protected-resource finding and must leave the versioned bucket intact. Inspect the decisions and saved-plan digests in `promotion.json`.

```sh
opa test packages/infrastructure/examples/destructive-change
python examples/infrastructure/integration/promotion.py \
  --gitlab-env "$GITLAB_HARNESS_DIR/env" --out /tmp/seikika-iac-results
```

The release gate controls the GitLab merge. The cloud and host operations before the gate are disposable preview deployments. Production credentials, real cloud billing, scale limits, provider IAM semantics and disaster recovery remain outside these observations. The failed CDK bucket check describes the emulator. It makes no assertion about deployed AWS CDK behavior on AWS.

See the [standard and research](../../docs/infrastructure-as-code-research.md), [package contract](../../packages/infrastructure/README.md) and [validation record](VALIDATION.md).

For the rendered reader checks, run `node examples/infrastructure/integration/check-ui.cjs /tmp/seikika-iac-results` from the checkout with the repository's Playwright browser installed, or set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` to Chromium. The check opens the Studio and Regional reports at 390 and 1280 pixels, reads failed controls and merge provenance, and checks accessibility and horizontal overflow.
