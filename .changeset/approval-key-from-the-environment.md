---
"seikika": minor
---

A shared portal that approves its child portals' actions needs `federation.signingKey`, the name of an environment variable that holds its signing key. It no longer keeps a key of its own in its state directory. If yours did, create a new key with `openssl rand -hex 32`, replace the old one in each child's `federation.acceptApprovalsFrom`, and delete `served/<portal>/signing-key` from the state directory. Until then the portal serves as before, and children's actions that need its approval stay blocked. `seikika run` in a checkout and a server in `dev` mode are unchanged.

On Linux, Seikika passes settings to OpenFGA in memory when it can create and reopen an anonymous file. Otherwise it uses a private temporary file. Each start of OpenFGA gets its own key, and the server checks that it reached OpenFGA before it uses that key.
