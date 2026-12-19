# Can Seikika replace a Kubernetes security graph query?

**Yes for this fixed review, with custom joins.** The experiment runs a Seikika portal with
the built-in runner, five typed kinds and two CEL rules. It uses neither Cartography nor
Neo4j. It tests a replacement design independently of [D12](../../docs/decisions/D01M7TCJ3230000000000000000.md).
It makes no comparison of product speed, developer preference or detection parity.

## Reproduce the result

Use Python 3.11+ and matching Seikika CLI, runner and assessments binaries on PATH.
Tested against a debug build of Seikika 0.14.0 at e89298c4. From the checkout root,
after building the binaries, run the following in a shell. Keep snapshot files in the
temporary directory. A real inventory can contain sensitive metadata.

```sh
export PATH="$PWD/target/debug:$PATH"
demo=$(mktemp -d)
cp experiments/security-catalog/{seikika.yaml,collect.py,test_poc.py,changes.py} "$demo"
cd "$demo"
python3 -B test_poc.py demo > snapshot.json
seikika validate .
seikika report . -o json --out before.json --html review.html
seikika report . --all
python3 -B test_poc.py -v
python3 -B test_poc.py profile
```

The generator stamps synthetic data with the current time. Regenerate it after 15 minutes.
The ten tests use separate temporary portals and fresh snapshots. They include assertions
that preserve observed limitations. A passing suite means those limitations still reproduce.
The paired controls and visibility probe check both rules directly in place of a broad
standards quality assessment.

| Pod | Expected decision | Why |
| --- | --- | --- |
| api | Review access | gateway selects api, which uses worker. The grant binding gives worker the config role. Payments owns checkout. |
| job | Both checks pass | Same account and role, different selector. |
| orphan | Ownership missing | Same load balancer, different account. The owner map lacks its application label. |

The platform team owns both checks. Review access when a LoadBalancer Service selects a pod
whose account has a direct namespaced RoleBinding to a Role permitting get on at least one
core ConfigMap. Check selectors and least privilege with the team before changing grants.
A LoadBalancer can be internal. This query cannot establish internet reachability, working
credentials, network policy, actual traffic or the sensitivity of a ConfigMap.

## What failed and what worked

1. **Native traversal.** The Account probe reads the mapped pod UID through inbound.runsAs
   but cannot see the computed pod balancers on the same edge. This agrees with the
   [single computed pass](../../docs/v1-spec.md). The [collector](collect.py) resolves selectors,
   joins bindings to account pods and copies Role rules onto bindings. The [portal](seikika.yaml)
   keeps the original edges and evaluates permission, service type and ownership in CEL.
   Changing the question may require another projection. This tests computed fields only.
2. **Coverage.** Missing lists, a broken page chain, mixed versions within a list, stale
   timestamps, duplicate keys, missing targets and several unsupported constructs stopped
   the report with exit 2. A syntactically complete empty binding list also simulated a
   filtered response. It cleared the access check exactly like a genuine revocation.
   Require independent scope and collection evidence before treating disappearance as repair.
3. **Identity.** The first evidence array counted five fields per failure. Grouping evidence
   by binding made a second binding a regression. A one-for-one substitution still passed
   even with --ci, as [the CLI intends](../../crates/seikika-cli/src/report.rs).
   [changes.py](changes.py) compares service, pod, account and binding-to-role keys, excluding
   owner. It distinguishes a team handoff from a grant replacement. Names are logical keys,
   so recreating an object under the same name can go unnoticed. There is no history store.
4. **Inventory.** The owner map is independent of the pod list. An undeclared app remains
   visible. A whole absent cluster cannot be detected from these inputs alone.

Try a one-for-one change in the demo directory within the freshness window.

```sh
python3 -B - <<'PY'
from test_poc import example, items
import json
from pathlib import Path
sample = example()
items(sample, "RoleBinding")[0]["metadata"]["name"] = "grant-two"
Path("snapshot.json").write_text(json.dumps(sample))
PY
seikika report . -o json --out after.json
python3 changes.py before.json after.json
```

The comparison exits 1 for any path change, 0 for identical paths and 2 for rejected evidence.
It reports one addition and one path no longer observed. It cannot decide whether the old grant
was revoked. Compare reports from the same cluster, scope and manifest.

## Local measurements

Three complete CLI report runs per shape, in seconds. Each run includes process startup,
snapshot reading, Python normalization, Seikika derivation and JSON output. The timer excludes
fixture generation and expansion of evidence into path tuples. The profile checks the totals
on every run. Local debug build, four CPU quota, synthetic namespaces.

| Records | Pods | Distinct paths | Failed pod checks | Run 1 | Run 2 | Run 3 |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 8 | 3 | 1 | 2 | 0.663 | 0.750 | 0.706 |
| 800 | 300 | 100 | 200 | 0.687 | 0.948 | 0.735 |
| 8,000 | 3,000 | 1,000 | 2,000 | 2.497 | 1.825 | 2.209 |
| 2,600 | 300 | 10,000 | 200 | 1.185 | 1.010 | 1.153 |

The last shape has ten matching Services and ten bindings per namespace. The failed pod
check count stays fixed while path count grows 100 times. Track both. The collector scans
pods in the namespace for every selector and buffers the batch. The profile leaves large
single namespaces, continuous updates, database writes and production latency untested.

## Input boundary and next decision

See [example()](test_poc.py) for the exact replay envelope. One cluster, Unix observation
time, owner map keyed by cluster/namespace/application and five arrays of Kubernetes List
pages. Each page carries the request token alongside response metadata and items. Resource
versions are compared within each kind only. Snapshot time, scope and owner labels are trusted.
No live API, credential handling, discovery of clusters, watches or cross-kind consistency
guarantees are implemented. Group subjects, ClusterRole references and selectorless load
balancers stop the run. ClusterRoleBindings and other access routes are outside the input model.

Before expanding to other providers, test an authorized disposable cluster against known
inventory and independent permission decisions. Include filtered and denied collection,
rollouts and a same-name recreation. Require every missing scope to block clearance and
every changed grant to appear in the comparison. Then try a second query using the same
raw edges to measure how much new join code it needs.
