# seikika-data-facts

Read declared YAML and JSON records and verify their evidence paths.

[Load service records from YAML files](https://seikika.com/packages/service-catalog/).

Run this command from the checkout root.

```sh
seikika-data-facts --json '{"data":[{"kind":"service","globs":["services/*.yaml"]}]}'
```

Each matching record appears on a separate line as JSON.
