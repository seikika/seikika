---
date: 2026-11-23
commit: 8c1c30be58
---

# Local deploy simulation

**Context:** Q19, [design/local-simulation.md](../design/local-simulation.md)

Read from GitHub: Score spec README and `score-v1b1.json` (`score.dev/v1b1`; containers, resources, HTTP and exec probes), `score-compose` README (Postgres outputs `host`/`port`/`name`/`username`/`password`; HTTP probes validated and ignored; limits ignored), Tilt README ("Kubernetes for Prod, Tilt for Dev"), kind README (v0.33.0, kubeadm nodes, CNCF-certified), Compose `develop.md` (`develop.watch`), floci-gcp README and `docs/services/cloud-run.md` (Cloud Run Admin v2, Docker execution injecting `PORT` and `K_*`, `gcloud` unsupported because it uses the v1 API; MIT; repo created 2026-05-17), Backstage `system-model.md` and root `catalog-info.yaml` at `feeadd4d4efcbda9f1573b95e356e0f3fc0b5d17`. Fetched Cloud Run's container contract (`0.0.0.0`, `PORT`, `SIGTERM` then about 10s) and the local test doc (`docker run -e PORT`). Search excerpts, not full reads: docs.tilt.dev (`docker_compose`, `tilt get`; the host is blocked), CNCF Score sandbox date 2024-07-08, Forgejo API docs and forgejo/forgejo#9285 (the API will never be the GitHub API), Backstage golden-path deploy (stateless container, external Postgres, sample catalog marked demo), Skaffold's Cloud Run deployer (needs a GCP project). **Not run:** Tilt, `score-compose`, kind, Helm, Forgejo, floci-gcp, `npx @backstage/create-app`. OpenFGA pin `d67ba7b1d2eaf945cffab3a9129ca1a4c7ad5251`. This repo: `seikika serve` binds `SEIKIKA_LISTEN` default `127.0.0.1:8080` and does not read `PORT`; the github connector already takes `GITHUB_API_URL`
