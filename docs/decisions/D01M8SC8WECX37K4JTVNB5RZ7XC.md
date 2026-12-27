---
id: D01M8SC8WECX37K4JTVNB5RZ7XC
decided: 2026-12-01
---

# Teams own the implementation of required capabilities

## Decision Outcome

An operator declares the responsible team, capability and file scope. A CI producer identifies the runner and engine, the revision tested and each file evaluated. Combine completed evaluations across implementations by file. Surface the contributing runs, skipped paths and files that still need evidence. Use the existing scorecard, reporter and agent interfaces to distribute the result. [Package](../../packages/capability-coverage) · [Provider comparison](../audits/meta-linter-interoperability.md)
