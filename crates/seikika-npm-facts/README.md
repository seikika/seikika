# seikika-npm-facts

Measure npm manifests, dependency ranges and CI install practices as NDJSON.

[Inspect npm manifests in a checkout](https://seikika.com/connectors/workspace/reference/).

Run this command from the checkout root.

```sh
seikika-npm-facts --json '{"packages":["**/package.json"]}'
```

Each matching record appears on a separate line as JSON.
