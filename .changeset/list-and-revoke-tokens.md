---
"seikika": minor
---

`seikika token list` prints the access tokens in a portal's database, and `seikika token revoke` ends some of them by ID or all of one user's. The next request with a revoked token gets HTTP 401. `seikika token create` prints the ID to revoke.
