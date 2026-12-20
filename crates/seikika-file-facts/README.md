# seikika-file-facts

Measure repository metadata, Markdown links and text patterns as NDJSON.

[Read matching files from a checkout](https://seikika.com/connectors/workspace/reference/).

Run this command from the checkout root.

```sh
seikika-file-facts --json '{"files":["docs/**/*.md"]}'
```

Each matching record appears on a separate line as JSON.
