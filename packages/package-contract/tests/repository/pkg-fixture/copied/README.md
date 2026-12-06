# Copied

It needs `sh`. Copy `scan.sh` into `tools/` before you include the package.

```yaml
include:
  - package: github:acme/standards/packages/copied@v1.0.0
    with:
      files: [src/*.sh]
```
