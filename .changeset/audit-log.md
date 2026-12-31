---
"seikika": minor
---

A served portal keeps an audit log: who signed in, changed something, asked for or approved an action, made or revoked an access token, and who was refused. With Postgres, administrators read it on the page **Audit log**, with `seikika audit` or from `GET /v1/audit`. Every event is also a line in the server's output. `audit` in the manifest sets how many days are kept, 400 by default, and which groups may read it. A token with the scope `audit:read` can copy the log to another system and do nothing else. Events hold names and never values, inputs or credentials.
