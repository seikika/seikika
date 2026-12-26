---
"seikika": minor
---

The first reads after a catalog change no longer wait for OpenFGA when the snapshot's own relationships settle who may see what. A rule that uses `and` or `but not` still asks OpenFGA when groups below it contain each other. Set `SEIKIKA_AUTHZ_CHECKS=verify` to compare the two, or `openfga` to ask OpenFGA every time. Reads also share their Postgres publication checks, and a read of one entity no longer walks the whole catalog to find its relations.

`seikika run --approve` in a checkout now ignores a group relationship the authorization model does not admit, as the server does. It also decides groups defined with `and` or `but not`, which it used to refuse.
