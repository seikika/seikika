# seikika-facts

[Read checkout files and manifests](https://seikika.com/connectors/workspace/reference/) without a running portal.

Run a command from the checkout root. Each record occupies one JSON line.

```sh
seikika-facts files --json '{"docs":["*.md"]}'
seikika-facts data --json '{"data":[{"kind":"service","globs":["services/*.yaml"]}]}'
seikika-facts cargo
seikika-facts npm
```

For package scripts, `select --json '{"globs":["apps/*/app.json"]}'` returns one
JSON object with the visible paths and the matching subset. Add `"yaml":true`
to return one line per match with its path, original text and parsed document
or a parse error. Git ignore rules and exclusions apply before selection.
