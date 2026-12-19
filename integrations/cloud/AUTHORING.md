# Author a replay package

Start from a documented list operation. Use a synthetic SDK response or
OpenAPI 3 JSON with one GET operation, a 200 application/json response and
an inline array of objects with string properties. The tool never contacts a
service or follows schema references.

```json
{"operation":"listStores","items":[{"tenant":"trial","key":"bucket","label":"Example","zone":"eu"}]}
```

Save the example as sample.json. Save the field map below as mapping.json.

```json
{"provider":"demo","kind":"store","operation":"listStores","scope":"tenant","id":"key","title":"label","region":"zone"}
```

```sh
python3 -B integrations/cloud/scaffold.py sample.json mapping.json cloud-demo
```

Review the generated package before use. Include cloud-inventory and cloud-demo
in a portal. Provide demo-plan.json with `{"provider":"demo","scopes":{"trial":{"minimum":{"store":1}}}}`.
Supply demo.json from a trusted exporter with provider demo, observed set to the
original Unix observation time and scopes.trial.store set to the complete list.
Run `seikika report . -o json`. The [executable example](../../experiments/cartography/test_authoring.py)
validates both input formats and a wrong-tenant case. The generated package
supports offline replay. Add authentication, bounded pagination, separate
identity checks and negative controls before enrolling any live collector.

## Guidance for an authoring agent

Read the protected [Worker standard](packages/cloud-cloudflare/README.md)
before writing a Worker. Declare telemetry explicitly, cover every deployable
environment and check the full Terraform plan or Wrangler configuration using
the gate in the protected checkout. Treat an unknown outcome as requiring
review. Never synthesize missing team approvals. For Kubernetes, consult the
[load balancer rule](allocate-load-balancer.md) before adding a Service.
