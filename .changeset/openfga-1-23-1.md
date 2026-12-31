---
"seikika": patch
---

`seikika install` and the server image use OpenFGA 1.23.1 instead of 1.22.1. It fixes [CVE-2026-137181](https://github.com/openfga/openfga/security/advisories/GHSA-637h-v79h-mvqf): when a permission check ran out of time, OpenFGA could give a wrong answer for a model that uses `and`, `or` or `but not`. If you set `SEIKIKA_OPENFGA_BIN` or have your own `openfga` on `PATH`, update that program yourself. The database needs no migration.
