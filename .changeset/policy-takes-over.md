---
"seikika": minor
---

An edited `seikika.yaml` or access model goes live when you restart a portal with a database. Before, the portal served nothing until `SEIKIKA_REPLACES_POLICY` named the policy it replaced.

- A policy that this database served before still needs that setting. An old instance that restarts during a rollout cannot take the portal back, and going back stays a deliberate step.
- `SEIKIKA_POLICY_CHANGES=approved` keeps the approval for every change.
