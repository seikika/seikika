# Deployment rehearsals

These scripts install Seikika the way its guides say, change it under traffic, break it and remove it. Run
them before a release that touches the image, the chart, the systemd unit or how the server starts and
stops. [What the last run showed](RESULTS.md)

This is maintainer work, and about the box: how Seikika is distributed and run.

## Run them

You need Linux with Docker, `helm` 3.19, `kubectl`, `openssl`, Python 3 and about 15 GB of free disk. No account
is needed. Everything listens on `127.0.0.1` only.

```sh
cargo build --locked --profile quick --workspace --bins
./image.sh ../../target/quick seikika:local seikika:next
./cluster.sh up
./cluster.sh load seikika:local seikika:next
python3 rehearse.py --image seikika:local --next-image seikika:next --out results.json
./cluster.sh down

./host.sh ../../target/quick
```

Name one or more checks to run only those, such as `rehearse.py … install upgrade`. `install` always has to
come first. Both scripts exit with 1 when a check misses its bar.

## What Kubernetes has to survive

`cluster.sh` starts three k3s nodes. The database is a Postgres outside the cluster that accepts only TLS, with a
certificate from a private authority. The namespace enforces the `restricted` Pod Security Standard. Six
clients read one entity through the ingress over HTTPS while the check runs, each read on a connection of its own.

| Check | What happens | Bar |
|---|---|---|
| `install` | The chart is installed with two instances | Ready within 120 s |
| `restricted` | The pods are inspected | Two pods on two nodes, a read-only root, and no cluster token |
| `access` | A person, a stranger, a wrong token, and a pod that the network policy leaves out | 200, 401, 401 and no connection |
| `secrets` | The release, the pods' definitions and the logs are searched for every credential | None found |
| `upgrade`, `rollback` | Another image, and back | No failed read, and the right image runs |
| `changed_portal` | A new manifest without approval, then with it, then the approval removed | No failed read, and the log names the setting |
| `pod_lost` | The instance that runs the connectors is killed with `kill -9` | Reads fail for at most 2 s. Another instance takes over within 15 s |
| `node_drained` | A node is drained | No failed read |
| `node_lost` | A node stops as if its power failed | Every read answers again within 60 s |
| `database_lost` | Postgres is away for 35 s | Reads are back within 10 s of its return, and no pod restarts |
| `own_account` | The portal reads its own cluster through its service account | Its own workloads appear |
| `removal` | The release is uninstalled and installed again | Nothing of it is left, the database has no connection from it, and the same values serve again |

## What a Linux host has to survive

`host.sh` boots systemd in a container and follows [`examples/linux-host`](../../examples/linux-host/README.md).
Programs come through `seikika install` from a local copy of what a release publishes. It checks HTTPS, that
strangers are refused, that `/metrics` is not public, who can read the credentials, a crash, a database that
starts late, a restart of the host, an upgrade and a stop.

## What they do not show

- The images hold programs compiled on this machine, on Ubuntu 24.04. The release's own image has Debian 12
  under it. The `image rehearsal` workflow starts that one, deploys it over the previous release's image on one
  database, and goes back ([`image-rollback-acceptance.sh`](../../scripts/image-rollback-acceptance.sh)).
- `upgrade` changes the image's label and nothing else. [`upgrade_policy.py`](../operations/upgrade_policy.py) covers
  going from one release to another.
- No cloud's load balancer, certificate service, storage or managed Postgres takes part.
- All nodes share one machine, so the times are not a promise about yours.
