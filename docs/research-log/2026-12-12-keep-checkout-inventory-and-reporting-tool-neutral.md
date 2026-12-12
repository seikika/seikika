---
date: 2026-12-12
---

# Keep checkout inventory and reporting tool-neutral

- Overview v4 inventoried 425 regular files and 23 units across ripgrep, Click,
  and p-limit. The retired discovery command is absent from CLI help. Tool pin
  export requires an explicit installer format. [Decision](../decisions/D01M9KWWKTH36FJNF9AENB75S6D.md)
- Converted a legacy Qlty report with the documented migration command. The
  normalized receipt preserved the original revision, per-file outcomes,
  finding IDs, and capability coverage totals. The CLI rejected the native
  bundle directly. [Migration](../../packages/capability-coverage/README.md#migrate-native-source-bundles)
- The six-team, eight-run rehearsal passed full, partial, replacement, missing,
  and target-only cases through the CLI and portal reports. The focused CLI
  tests, Clippy, portal validation, and generated CLI reference checks passed.
  [Rehearsal](../../experiments/capability-coverage/README.md)
