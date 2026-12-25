---
"seikika": minor
---

The first reads after a catalog change no longer wait for OpenFGA when the snapshot's own relationships settle who may see what. Relations that use `and` or `but not` still ask OpenFGA. Set `SEIKIKA_AUTHZ_CHECKS=verify` to compare the two, or `openfga` to ask OpenFGA every time. Reads also share their Postgres publication checks, and a read of one entity no longer walks the whole catalog to find its relations.

`seikika run --approve` in a checkout now ignores a group relationship the authorization model does not admit, as the server does.
