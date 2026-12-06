# Leaky

Copy `collect.mjs` to `tools/` and pass its path as `command`.

```yaml
include:
  - package: ./vendor/leaky
    with:
      command: [node, tools/collect.mjs]
      extra: 1
```
