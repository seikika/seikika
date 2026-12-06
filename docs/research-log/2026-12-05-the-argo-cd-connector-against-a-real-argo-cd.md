---
date: 2026-12-05
---

# The Argo CD connector against a real Argo CD

`crates/seikika-connector-argocd` (decision D01M944WKK8VSJEPRFPPDH137R7) was run against a real
Argo CD v2.6.15 in a local single-node k3s cluster, as well as against the stand-in its tests use.
Conclusion: the connector reads, syncs, verifies, prunes and cancels on a real Argo CD. Four of
Argo CD's responses differed from what the API docs suggest, and the stand-in now mirrors each one.

**Environment.** quay.io was blocked, so the image came from `docker.io/argoproj/argocd:v2.6.15`
(the upstream `install.yaml` for v2.6.15, with its image references rewritten). k3s v1.34.1 ran
from the binary in `rancher/k3s:v1.34.1-k3s1` on the host with `--docker`, because k3s inside
Docker could neither trust the session's proxy CA nor start nested runc. The sandbox kernel
refuses a negative `oom_score_adj`, so a test-only dockerd runtime wrapper clamped it to 0. The
applications deployed ConfigMaps from a local `git daemon`. Neither the wrapper nor the cluster is
part of the repository.

| Argo CD behaviour (v2.6.15) | What the connector does |
|---|---|
| `GET /api/v1/applications/{name}` for a missing app returns 403 `permission denied` (code 7), the same as a denied read | Lists by `name` and `appNamespace` to tell them apart: 404 `application 'x' not found` means `not_found`; a listed app means the token was denied |
| An empty list returns `"items": null` | Treated as an empty snapshot |
| No token returns 401 `no session information` | Fails with the status; the token never appears in the error |
| Terminating with no operation returns 400 `Unable to terminate operation. No operation is in progress` | `cancel` only terminates an operation it finds pending or running |
| A terminated sync ends phase `Failed` with message `Operation terminated` | Reported as `cancelled`, not `failed` |
| RBAC, read from the v3.2.0 source: `get` needs `applications, get`; `sync` and terminate need `applications, sync` | Documented on the reference page |

| Check | Result |
|---|---|
| `seikika connector test` (conformance kit) against the real Argo CD | 19 passed |
| `scripts/argocd-acceptance.sh` with `ARGOCD_URL` set | A verified sync: `verification.held` true, `held_before` false; the ConfigMap was deployed and the operation's `info` carried the run id |
| A sync that Argo CD fails | `state: failed` with Argo CD's message; exit 1 |
| A sync with `prune: true` after a resource was removed from git | The old ConfigMap was deleted and the run verified |
| A `cancel` command sent to a fresh connector process while a sync was running | Running → terminated → `cancelled`, found by the `seikika-command-id` info entry with no state kept in the connector |
| `refresh` of a deleted application | `not_found` |
| `refresh` with a `url` whose path is wrong (Argo CD answers 404 `text/plain`) | An error per id, no `not_found`: only a 404 carrying Argo CD's gRPC NotFound (code 5) means an application is missing |
| `scripts/argocd-acceptance.sh` against the stand-in; `cargo test -p seikika-connector-argocd` | Pass; 7 unit and 18 integration tests, every message validated against `connector-messages.schema.json` |

`tests/fixtures/argocd-2.6.15-application.json` is an Application read from that cluster, with
`managedFields` removed; a unit test maps it the same way as the stand-in's records.
`examples/argocd/fixtures/argocd.ndjson` holds two records the connector produced there, with the
repository URL replaced by `https://git.example.com/platform/apps.git`.

An independent review of the first candidate found five bugs, fixed with a test each before the
commit. A 200 response that is not JSON, from a proxy or Argo CD's UI, read as an empty list and
would have closed the snapshot. A cancel read the previous run's id while its own sync waited. A
terminate that lost a race with the sync's end failed. A second delivery of a run that lost the
race to start the sync failed instead of tracking it. Argo CD's `TerminateOperation` (read in its
source) marks the *current* operation state, which is the previous operation's until the
controller starts a requested one; the stand-in now does the same, and the connector waits for a
requested sync to start before it terminates it. Not fixed, and documented: Argo CD keeps only the
latest operation, so a sync replaced before Seikika reads it again times the run out.

Running the example through `seikika run` found a bug in Seikika: a checkout resynced every
recorded kind, including kinds the connector cannot resync. `report/connector.rs` now resyncs only
the kinds in `capabilities.resync`. `seikika validate` now also rejects a `refresh` scope the
connector does not declare (`xref.refresh-scope`).

Not verified: Argo CD 3.x (the RBAC rows come from the v3.2.0 source, not a running server),
applications in any namespace other than `argocd` on a server with `application.namespaces` set,
and multi-source applications beyond the record shape.
