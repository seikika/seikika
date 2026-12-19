# Can Seikika answer these Cartography queries?

See the [follow-up field notes](NOTES.md) for live validation and branch prevention.
The [larger graph replay](NOTES.md#side-by-side-replay) checks whether the
[incremental derivation engine](../../docs/design/incremental-derivation.md)
produces the same results as a full refresh after each change.

Both pipelines returned the exact expected rows in 27 paired replays on synthetic
inputs. The [source packages](../../integrations/cloud/README.md) can answer these
four questions offline. Provider discovery, full effective-access analysis and
general Cartography replacement remain open.

## Comparison

Median seconds across three full loads per implementation and size on one local machine
with four CPUs of quota. Each row includes loading and extracting results. The last
two sizes count namespaces with eight Kubernetes objects apiece. A path contains
a Service, Pod, ServiceAccount, RoleBinding and Role.

| Input | Size | Expected rows per run | Seikika | Cartography |
| --- | ---: | ---: | ---: | ---: |
| AWS S3 buckets | 10 | 10 | 0.239 | 0.070 |
| AWS S3 buckets | 100 | 100 | 0.277 | 0.351 |
| AWS S3 buckets | 1,000 | 1,000 | 0.509 | 0.359 |
| Azure storage accounts | 10 | 10 | 0.346 | 0.044 |
| Azure storage accounts | 100 | 100 | 0.402 | 0.058 |
| Google Cloud Storage buckets | 10 | 10 | 0.323 | 0.044 |
| Google Cloud Storage buckets | 100 | 100 | 0.365 | 0.052 |
| Kubernetes namespaces | 2 | 1 | 0.606 | 0.360 |
| Kubernetes namespaces | 20 | 10 | 0.510 | 0.188 |

[All S3 trials](results.json) · [Azure and GCP trials](storage.json) ·
[Kubernetes trials](cluster.json) · [Registered checks](proposals.json)

Cartography had a lower median in eight of nine cases. The timing comparison has
important limits. Seikika started fresh subprocesses, parsed the portal and wrote
local results. Storage runs include adapter conversion, NDJSON and CLI derivation.
Kubernetes runs include the runner and full JSON report. Cartography used an imported
library and a persistent Neo4j service. Parent scope creation, Python imports,
database startup, fixture construction and cleanup were outside the timer. We
alternated order and emptied the test inventory between trials. The JVM and database
caches stayed warm. The first two-namespace Cartography load took 4.587 seconds,
then 0.360 and 0.121. An earlier development run put the 1,000-bucket medians at
0.539 and 0.545 seconds. The ordering changed on replay. Avoid throughput, cost or
production capacity conclusions from these runs.

## What was compared

- **Storage membership.** Each pipeline must produce the exact multiset of scope,
  native ID and location. Seikika reads the resolved inScope edge. Cartography loads
  its own schemas, then reads RESOURCE edges in Neo4j. The AWS fixtures use two
  accounts. Azure and GCP each use one scope per trial, so they cannot test cross-scope
  attribution. Azure IDs are lowercase for comparison. The synthetic GCP project
  number also serves as the project ID for this fixture.
- **Configuration review.** Even-numbered namespaces contain a direct ConfigMap get
  grant. Odd namespaces split get and configmaps across different rules. A batch
  pod shares the account and an unprivileged pod shares the Service. Seikika evaluates
  CEL over the catalog. Cartography uses its native Kubernetes transforms and loaders,
  then custom Cypher and a Python predicate over the serialized Role rules. This is
  a comparison of a specific query, without a claim about bundled security rules.
- **Grading.** Missing, extra, duplicated or misattributed rows fail the exact match.
  [Storage controls](controls.json) and [path controls](kube-controls.json) exercise
  reordered successes, wrong scopes and duplicate rows. An independent review also
  checked the ground truth and changed individual path columns. All fixtures are
  public. No claims about developer preference follow from this test.

The first Kubernetes harness attempts stopped at a client deserialization signature
mismatch and a Neo4j record indexing error. The fixes supply JSON content type and
convert each record to a tuple before indexing. We restarted the database and reran
all comparisons with the corrected readers. No failed setup attempt counted as a
completed trial. Per-run output includes counts, order, digests and elapsed time.

## Reproduce

Use the [source build and package tests](../../integrations/cloud/README.md).
The base checkout was e89298c4 with the accompanying traversal changes, a debug
CLI reporting 0.14.0, Java 21 and Python 3.12.14. Cartography warns that its test
matrix covers Python 3.13 and later. Python 3.12 completed these replays.

Use a dedicated, empty Neo4j Community 5.26.0 instance bound to 127.0.0.1 on
Bolt port 17687. Set REPLAY_PASSWORD for the local neo4j account. The scripts
create constraints, load fixtures and delete their generated nodes. They require
exclusive access. Discard the test database after a stopped run. Do not use a
shared database. The run here used a 768 MiB maximum heap and 128 MiB page cache.

From the repository root, with the rebuilt CLI and connectors on PATH, run the
following in a disposable Python environment. Each script rewrites its results.

```sh
python3 -m pip install cartography==0.145.0 kubernetes==37.0.3
python3 -B experiments/cartography/run.py
python3 -B experiments/cartography/workloads.py
python3 -B experiments/cartography/storage.py
```

The AWS, GCP and Azure cases use synthetic metadata only. No live credentials,
provider quotas, incremental server latencies, network policies, full IAM policies,
vulnerability correlation, alternate providers or production database durability
were tested. The next deployment decision needs independent live coverage evidence
and a larger graph with a measured rate of changes.
