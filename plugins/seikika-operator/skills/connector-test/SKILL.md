---
name: connector-test
description: >-
  Runs the connector conformance kit against a connector binary over stdio. Use when a connector crate changed, and before calling that connector done.
---

# seikika connector test

1. Pass --name as the connector's name in the manifest and --portal as the portal directory.
2. Put the connector program after --.
3. Read which checks failed. Do not skip a failing check by changing the kit.
4. After adding or changing a connector instance, such as a package's second instance of a
   connector, run `--all` on the portal with a source build that lists it in `seikika connector test --help`. It starts every in-image instance with its own config and
   checks only its `register` message: that the capabilities name just that instance's `records`.
   A `FAIL` names the undeclared kinds; declare them, or configure the instance so the connector
   stops advertising them.

```
seikika connector test --name workspace --portal .seikika -- target/debug/seikika-connector-workspace
seikika connector test --all --portal .seikika
```

Do not omit the -- before the program. If it fails, the binary is missing or a conformance check failed.
