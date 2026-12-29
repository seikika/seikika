# Components and the tools around them

A component with an annotation for each of twelve tools, and one [tool package](../../packages/tools/README.md)
for each tool they name. The component's page shows its builds, pull requests, incidents, errors and code
quality. The component `checkout` has the narrower annotations: lists, a label, a query and single pipelines. The portal also has a tech radar, and shows the component's README and decision records.
[Set this up in your portal](https://seikika.com/next/operators/tool-panels/) ·
[Design](../../docs/design/tool-panels.md)

| File | Holds |
| --- | --- |
| [`seikika.yaml`](seikika.yaml) | The packages, two connectors, a scorecard over the radar's entries and one over the facts of Tech Insights |
| [`catalog/`](catalog/) | One `catalog-info.yaml` per repository, with a README, a decision record and a documentation page |
| [`radar.json`](radar.json) | A radar in the format of Backstage's plugin, to copy |
| [`fixtures/`](fixtures/) | What the connectors read from `radar.json`, `catalog/` and the stand-in Argo CD |

```sh
seikika report examples/tool-panels --fixtures   # the scorecards, without any tool
scripts/tool-panels-acceptance.sh                # a served portal over a stand-in of each tool
```

A panel's lines are read when someone opens the page, so the report does not have them.

## Open it in a browser

The addresses in `seikika.yaml` are those of a stand-in that holds one answer for each request. Run these
from the root of a checkout, each server in its own terminal:

```sh
cargo build -p seikika-cli -p seikika-connector-http -p seikika-connector-git-files \
  -p seikika-connector-argocd
cargo run -p seikika-connector-http --example mock-tools -- 8090
cargo run -p seikika-connector-argocd --example mock-argocd -- 8091
```

The stand-in refuses a request without the credential it expects. `scripts/tool-panels-acceptance.sh`
sets each one near its top. Export the same variables, with `ARGOCD_URL=http://127.0.0.1:8091` and
`SEIKIKA_CONNECTORS_DIR=$PWD/target/debug`, then start the portal:

```sh
cd examples/tool-panels && ../../target/debug/seikika serve .
```

Open <http://127.0.0.1:8080/#entity/component%3Adefault%2Fpayments>.

## Use your own tools

Replace each `url` with the tool's own address, remove the packages you do not use, and set the secrets
that the rest name. The [guide](https://seikika.com/next/operators/tool-panels/) lists them.
