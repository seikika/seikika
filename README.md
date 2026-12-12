# OpenClauseSpec

OpenClauseSpec lets authors give a written requirement a stable ID, state the evidence a tool must provide, and link the requirement to prerequisites. The reference compiler turns YAML packages into linked documentation for people and agents and an offline evidence validator.

This repository owns the [v1alpha1 format](FORMAT.md), [reference engine](engine/README.md), and conformance examples. Its release version lives in [VERSION](VERSION). The format version in `apiVersion` identifies the grammar. The version in each `standard.yaml` identifies that package's edition. A collector pins the version and digest of the evidence contract it implements.

## Run the example

Use Python 3.10 or newer. From the repository root, set up a virtual environment and install the pinned compiler dependency.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install -r requirements.txt
.venv/bin/python -m unittest discover -s engine -v
bundle="$(mktemp -d)"
.venv/bin/python engine/compile.py examples/checksums examples/release --out "$bundle"
python3 "$bundle/validate.py" --subject examples/subject.json --receipts examples/receipts.json
```

The checksum clause and its dependent review clause pass. Substitute `examples/missing-evidence.json` for the receipt file to see missing evidence and a blocked prerequisite. Read `standard.html`, `agent.md`, or `source-map.json` in the compiled bundle. The example receipts illustrate the wire format using sample measurements.

## Integrate a runtime

Use the compiler and validator as command-line programs. Compile a spec package by itself for review or bundle several packages to resolve dependencies. An implementer enrolls subjects, collects measurements with native tools, and writes receipts for the declared contracts. The validator reports clause verdicts and links each verdict to the original YAML. An operator decides how to apply the verdicts in a local workflow.

For a pinned downstream snapshot, start from a release tag, retain the engine files and verify their bytes against that release. Format semantics and conformance changes start here. Runtime policy, collectors, and integration tests live with the implementer.
