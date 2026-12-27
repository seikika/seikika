---
id: D01M8M71YXE5TZSS5Y1KP5JX5YB
decided: 2026-11-29T17:59:00Z
---

# Compose local component portals through explicit direct edges

## Decision Outcome

A portal may name component working directories and manifests inside its own
working directory. Each component may do the same. Each evaluates its own
standards and explicitly includes shared packages. The operator can validate
the tree or build an offline publication with source-qualified results. An edge
grants no federated action, approval or server access. This extends the
[publication design](../design/federation-inventory.md) to one checkout.
See the [proposal and validation](../design/component-portals.md).
