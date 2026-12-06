---
date: 2026-11-20
commit: 2fe505b62f
---

# M3: authentication and authorization

DSL → JSON converter equals `fga model transform` for the reference model and an all-operators model. The reference `.fga.yaml` passes through the Authorizer (`seikika test`: 3/3 tests, 16/16 checks, 3/3 ListObjects). Authn tests: IAP-style ES256 and OIDC RS256 JWTs verified against a JWKS; wrong audience, expiry and tampering rejected; PATs and dev headers. `scripts/m3-acceptance.sh` (Postgres 16 + OpenFGA v1.22.1 as a co-process over the tuple view): A3 (erin: levels, rules redacted with "members of group:checkout and portal admins"), A4 (bob: failing rules and fixes), A10 (erin's preview → 403 naming `can_install_apps`; bob → 200), PAT → `user:alice`, membership removal enforced after **0.63 s** (SLO 60 s), and OpenFGA's own tuple table holds **0 rows** (21 rows served through the view). In-memory OpenFGA test: revocation after 125 ms
