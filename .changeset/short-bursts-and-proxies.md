---
"seikika": patch
---

- Programs that share one token can send more short searches and lists at once. Before, the portal answered some of 40 with HTTP 429.
- The Backstage connector reads the catalog again when a proxy in front of Backstage refuses `POST` requests. It then does not name the APIs that Backstage does not have, and logs why.
- A link such as `#catalog/constructor` shows that the page does not exist. Before, the page stayed blank.
