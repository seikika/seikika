# Integrations against independent software

These runs test Seikika's connections to hosted services without an account at any of them. What they
show, and what they cannot, is in [integration evidence](../../docs/design/integration-evidence.md).
Everything runs on one Linux machine and nothing is sent to anyone, except where a run says that it
reads a public service.

Build first, from the checkout root:

```sh
mise run build
npm --prefix scripts/github-emulate ci --ignore-scripts
```

| Run | Needs | Passes when |
|---|---|---|
| `experiments/real-integrations/github-sign-in/run.sh` | Playwright with Chromium, openssl, PyYAML, `SEIKIKA_OPENFGA_BIN` | Six lines start with `ok` |
| `python3 experiments/real-integrations/messages/run.py target/debug/seikika` | Root, docker, psql, openssl, PyYAML, `SEIKIKA_OPENFGA_BIN` | The last line ends with `PASS` |
| `python3 experiments/real-integrations/cloud-clusters/run.py CONNECTOR AUTHENTICATOR` | Root, docker, openssl, [requirements.txt](cloud-clusters/requirements.txt), and ports 80, 443, 6443, 18080 and 21362 | The last line ends with `PASS` |
| `python3 experiments/real-integrations/code-hosts/gitlab.py CONNECTOR` | docker, openssl, and the GitLab of `scripts/gitlab/harness.sh up` | The last line ends with `PASS` |
| `experiments/real-integrations/code-hosts/public.sh` | cargo, git, and the network: it reads public repositories on GitLab.com, Bitbucket Cloud and Azure DevOps | The last line ends with `PASS` |
| `python3 experiments/real-integrations/code-hosts/portal.py target/debug/seikika` | The same GitLab, PyYAML, `SEIKIKA_OPENFGA_BIN` | The last line ends with `PASS` |

`CONNECTOR` is `target/debug/seikika-connector-kubernetes` for `cloud-clusters`, and
`target/debug/seikika-connector-git-files` for `code-hosts`. `AUTHENTICATOR` is a build of
[aws-iam-authenticator](https://github.com/kubernetes-sigs/aws-iam-authenticator): in its v0.7.25
source, run `GOWORK=off go build -mod=mod ./cmd/aws-iam-authenticator`.

`messages` and `cloud-clusters` run a program in its own mount namespace, where `/etc/hosts` leads a
service's real name to this machine. The machine's own `/etc/hosts` does not change. Passwords in these files belong to
the runs. Do not copy the servers' settings.
