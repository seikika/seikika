---
"seikika": minor
---

The SCIM connector works with Microsoft Entra ID and Okta: it accepts PATCH, looks people and groups up, supports nested groups, and keeps its state in the portal, so a restart loses nothing. After an upgrade, provision everyone again and start the connector once with `--remove-unprovisioned`. `SEIKIKA_SUBJECT_EXTERNAL_ID` matches a sign-in by an ID that never changes. A remote connector can keep a memory at the portal and store a batch only if what it read has not changed. No real tenant has been tried yet.
