---
title: Replay a portal tree on a second host
description: Move a complete dataset between jobs, rebuild a service relation and review queue, and capture native fields from SQLite.
availability:
  requires: [distributed-inputs]
---

A report and a reviewer need to work from the same evidence. Capture the entire tree once and give each a copy.

Use two directories on one machine to play both roles. The reader should reconstruct the API's dependency on its database and find one pending review without connecting to the database, reading fixtures or starting connectors.

Use a [portable dataset](/data/formats/) for interchange.
For two jobs under one operator using the same CLI build, you can also
[save a private checkpoint](#capture-a-store-in-a-private-checkpoint).
To share measurements from one tool, [reuse observations](/data/collect/).

## Set up two workspaces

Start in a trusted Seikika source checkout on Linux with Bash, Python 3.11
or later, SQLite and `sha256sum`. Use an absolute directory on `PATH` for
a matching [source build](/start/install/#build-from-source).
Check that `seikika report --help` lists `--export-dataset` and
`--input-stores`. Start at the checkout root.
Keep the same shell throughout. Stop if any command fails unexpectedly.

Use the [federation fixture](https://github.com/seikika/seikika/blob/main/examples/portable-observations/federation.py)
to create this tree and add one project for review.

- Company has one project and its review rubric.
  - Payments has two service records. The API uses the database.
    Its tier comes from a native value written directly to the portal.
    - Gateway supplies a public report to Payments through a command.

The export also includes a restricted note, `private-case`. The public
report omits it. Limit access to the raw export before any transfer.

Create the tree in a temporary directory. The fixture uses the same
Python path on both sides.

```bash
repo=$PWD
work=$(mktemp -d) &&
(
  cd examples/portable-observations &&
  python3 -B - "$work" <<'PY'
from pathlib import Path
from sys import argv
from federation import checkout
checkout(Path(argv[1]) / "producer")
PY
) &&
cd "$work" &&
pwd
```

Add the project and a question about its tests. Copy only the two manifest
files to the reader. These declarations authorize local mapping and review.
The producer keeps the project record and its example revision.

```bash
(
set -e
mkdir producer/.seikika/fixtures
cat >>producer/.seikika/seikika.yaml <<'YAML'
connectors:
  - {name: catalog, package: catalog, runtime: remote, records: [project]}
kinds:
  - name: Project
    identityFrom: [connector:catalog]
    fields: {hash: {type: string}}
    sources: {default: [connector:catalog]}
    map:
      - from: catalog/project
        id: "'project:api'"
        set: "{'hash': record.hash}"
rubrics:
  - name: project-review
    kind: Project
    criteria: [{name: tested, question: Does the project test its main paths?}]
YAML
cat >producer/.seikika/fixtures/catalog.ndjson <<'JSON'
{"type":"record","kind":"project","externalId":"project:api","data":{"hash":"0123456789ab"}}
JSON
mkdir -p reader/.seikika reader/payments/.seikika
cp producer/.seikika/seikika.yaml reader/.seikika/
cp producer/payments/.seikika/seikika.yaml reader/payments/.seikika/
)
```

## Export the tree

After [creating both workspaces](#set-up-two-workspaces), run the export
from `$work`. One operator controls this disposable example. The label `tree:demo`
identifies these fixtures. For production, bind the state to a verified
revision of all effective inputs. Allocate a new ID for each export.
Keep every output private and separate from any directory you publish.

```bash
tree=(--tree --fixtures --input-state tree:demo)
export_id=(--dataset-id team-7 --dataset-issuer ci --dataset-scope org)
seikika report producer/.seikika "${tree[@]}" "${export_id[@]}" \
  --export-dataset export >first.json &&
pin=$(sha256sum export/dataset.json) &&
pin=${pin%% *} &&
printf '%s\n' "$pin"
```

Check the `exported` event on standard error. Its `sha256` must equal
`$pin`. The event counts two portals. The Gateway report travels inside
Payments as a receipt. Keep every part private.

| Handoff | What the next job needs |
| --- | --- |
| Data | The whole `export` directory, including `dataset.json` and all digest-named parts |
| Reader checkout | Matching declarations, includes, packages and review grants |
| Separate trusted channel | The approved root digest, state, permitted age and source selection |

On different hosts, [transfer the dataset privately](/data/share/).
Authenticate the producer and verify the inventory, original measurement
ages and permissions for every child before approving the digest.
Computing the expected digest from a download would let the sender approve
its own files. For independent publishers,
[check each publisher's signature against your local grant](/data/trust/)
on every read.

## Rebuild and compare

Stay in `$work` after [exporting the tree](#export-the-tree).
Replay on the reader with the original selection. Here `--fixtures` identifies how the
producer collected the data. The CLI reads the approved parts even though
the reader has no fixture files.

```bash
read_args=(--dataset export --inputs-sha256 "$pin" --max-input-age 3600)
seikika report reader/.seikika "${tree[@]}" "${read_args[@]}" >second.json &&
python3 -B - <<'PY'
import json
from pathlib import Path

def api(path):
    tree = json.loads(Path(path).read_text())
    team = tree["children"][0]["report"]
    assert team["children"][0]["report"]["portal"] == "Gateway"
    return team["entities"]["service:api"]

result = api("second.json")
assert api("first.json") == result
assert any("private-case" in p.read_text() for p in Path("export").glob("*.ndjson"))
assert "private-case" not in Path("second.json").read_text()
print(result["fields"]["tier"], result["relations"]["out"][0]["to"])
assert Path("producer/payments/.seikika/calls").read_text() == "read"
assert not Path("reader/payments/.seikika/calls").exists()
PY
```

Expect a `reused` event and `gold service:db`. Both reports resolve
the same native tier and dependency. The restricted note `private-case`
remains in the raw export and stays out of the public report. The Gateway
command ran once at capture and zero times on the reader.

Use the same approved inputs for the assessment queue. The assessment
command detects the tree from the dataset's root manifest.

```bash
seikika assess check reader/.seikika --fixtures --input-state tree:demo \
  "${read_args[@]}" --queue --with-briefs
```

The reader validates the whole tree and lists work for the root portal.
Expect `1 pending, 1 shown` and a `missing-assessment` for `project:api`.
Under **Verified inputs**, check that `inputBundleSha256` equals `$pin`.
The [assessment brief](/operators/assessments/) lists the `tested`
criterion and shows revision `0123456789ab`. A reviewer still needs
to inspect the tests at that revision.

Test a reader expecting a different revision.

```bash
status=0
seikika report reader/.seikika --tree --fixtures \
  --input-state tree:other "${read_args[@]}" || status=$?
echo "exit $status"
test "$status" = 2
```

Expect `dataset source state differs` and `exit 2`. If a real job sees
this error, check its approved revision. Request a new capture for the
intended state. Never copy a new expectation from the rejected data.

The portable replay is complete. [Clean up](#finish-safely) or continue
with the optional store capture below.

## Capture a store in a private checkpoint

This optional example needs the producer fixtures and reader declarations.
If you arrived here directly, [set up both workspaces](#set-up-two-workspaces)
through the manifest copies. Skip the portable export and return here.
Stay in `$work` with `$repo` set to the checkout root.

Replace the fixtures with two SQLite stores. A store
supplies **all** connector records and native fields for its component.
This includes data from remote connectors that normally push to a server.
The example changes the API tier from the fixture's gold to a stored silver.

In the temporary directory, create two disposable databases. The
[example adapter](https://github.com/seikika/seikika/blob/main/examples/federated-storage/adapters/sqlite_store.py)
initializes tables on startup. Use copies for real data. Only the
setup code below writes records and a native value.

```bash
python3 -B - "$repo/examples/federated-storage/adapters/sqlite_store.py" <<'PY'
import json, sys
from pathlib import Path

script = Path(sys.argv[1])
sys.path.insert(0, str(script.parent))
from sqlite_store import handle, meta, open_db

config = {}
for scope, name in ((".", "root.db"), ("./payments", "team.db")):
    db = open_db(name)
    source = "inventory" if name == "team.db" else "catalog"
    base = Path("producer") / scope / ".seikika/fixtures"
    rows = (base / (source + ".ndjson")).read_text().splitlines()
    changes = [dict(json.loads(line), op="upsert") for line in rows]
    handle(db, dict(op="apply", connector=source, changes=changes))
    if name == "team.db":
        handle(db, dict(op="put_native", values=[
            dict(entity="service:api", field="tier", value="silver")
        ]))
    config[scope] = dict(command=[sys.executable, str(script), name],
                         epoch=meta(db, "epoch"), version=int(meta(db, "version")))
    db.close()
Path("stores.json").write_text(json.dumps(config))
PY
```

The operator's [store map](/data/formats/#store-map) pins the database
generation and version of each component. Keep this executable configuration
on the capture host. For a production job, verify the pins independently.
Coordinate a consistent read across the stores, reviews and child reports.
The CLI checks each store separately.

```bash
(
set -eo pipefail
seikika report producer/.seikika --tree --input-state sql:demo \
  --input-stores stores.json --capture-inputs stored >store.json
bundle_pin=$(sha256sum stored | cut -d' ' -f1)
seikika report reader/.seikika --tree --input-state sql:demo \
  --replay-inputs stored --inputs-sha256 "$bundle_pin" --max-input-age 3600 >result.json
python3 -B - <<'PY'
import json
from pathlib import Path
team = json.loads(Path("result.json").read_text())["children"][0]["report"]
api = team["entities"]["service:api"]
print(api["fields"]["tier"], api["provenance"]["tier"])
assert api["relations"]["out"][0]["to"] == "service:db"
PY
)
```

Expect `captured`, then `reused`, and `silver native` with the same
dependency. A changed epoch or version blocks capture. Check which store
copy the adapter opened before authorizing a new snapshot. To use portable
files for this run, replace `--capture-inputs stored` with the export options
above, a fresh export ID and a new directory. Keep `sql:demo` on both sides
and omit `--fixtures`. [Clean up](#finish-safely) when finished.

## Package earlier coverage and lint results

This optional example needs no portal tree. To share
[two saved measurements](/data/collect/), start at the trusted checkout
root with the [same tools](#set-up-two-workspaces). If you ran either tree
example, [finish it first](#finish-safely).

Use a new temporary directory. The controller simulates the times and
exit codes of two successful jobs. It prints the digest of its plan.

```bash
repo=$PWD
work=$(mktemp -d) &&
cd "$work" &&
pwd
```

Export the packets and replay them in this workspace.

```bash
(
set -eo pipefail
app="$repo/examples/portable-observations"
now=$(date +%s)
job=(--revision demo --attempt demo-1 --coverage-time "$now" --coverage-exit 0)
job+=(--ruff-time "$now" --ruff-exit 0 --ruff-target app.py)
python3 -B "$app/prepare.py" "$app" packets "${job[@]}"
select_app=("$app" -o json --skip seikika,seikika-assessments --input-state tree:demo)
select_app+=(--dataset-plan packets/plan.json)
seikika report "${select_app[@]}" --dataset-id run-1 --dataset-issuer ci --dataset-scope team \
  --export-dataset measurements >out.json
app_pin=$(sha256sum measurements/dataset.json | cut -d' ' -f1)
printf 'Dataset pin %s\n' "$app_pin"
seikika report "${select_app[@]}" --dataset measurements \
  --inputs-sha256 "$app_pin" --max-input-age 3600 >replayed.json
python3 -B - <<'PY'
import json
from pathlib import Path
for part in json.loads(Path("measurements/dataset.json").read_text())["parts"]:
    name = part["sha256"] + ".json"
    assert (Path("packets") / name).read_bytes() == (Path("measurements") / name).read_bytes()
print(json.loads(Path("replayed.json").read_text())["scores"]["quality"]["file:app.py"])
PY
)
```

Expect `gold`, with both `clean` and `covered` passing. The checks compare
each packet byte for byte. For a real handoff, keep the trusted plan
outside the export on both hosts. Verify it separately against the
controller's digest. Compare the printed dataset pin with the `reused`
event. The plan and the dataset have different digests.

## Finish safely

Return to the checkout and print the private directory path.

```bash
cd "$repo"
printf '%s\n' "$work"
```

Remove that temporary directory after inspecting the result. In a real
deployment, withdraw the pin on expiry and delete private copies according
to your retention policy. Recollect after a change to the portal definition.
Use [live collection](/data/collect/) when you need a new publication or
a current identity check.
