---
name: doctor
description: >-
  Checks that every in-image connector resolves and every declared tool is at its pinned version. Use when a portal should be runnable, and after install.
---

# seikika doctor

1. Run the command on the portal directory.
2. Read each missing connector, prerequisite or tool. Exit 1 means something is missing.
3. Install what it names, then run it again. Pass --mise to print the mise tools section instead of checking.
4. Read the `connector confinement` line. `UNCONFINED` means this host has no Landlock, so serve
   would start in-image connectors without it; that is a warning, not a failure. `REFUSED` means
   `SEIKIKA_CONNECTOR_CONFINEMENT=required` is set as well, so serve would not start them.

```
seikika doctor .seikika
seikika doctor .seikika --mise
```

Do not ignore an exit code of 1. If it fails, a connector binary or a declared tool is absent or at the wrong version. A `MISSING connector` line says how to get the binary (`cargo build -p …` in a Seikika checkout, otherwise a release or `SEIKIKA_CONNECTORS_DIR`), and the line after lists the `--skip` value that lets other commands run without those connectors meanwhile. A `MISSING connector …: prerequisites` line means the binary is there but a runner job's `check` found something it needs absent, such as `mise` on `PATH` or PyYAML; the indented lines under it name each one.
