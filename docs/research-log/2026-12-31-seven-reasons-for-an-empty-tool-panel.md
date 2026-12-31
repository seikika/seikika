---
date: 2026-12-31
---

# Seven reasons for an empty tool panel


**Result.** Agents who set up tool panels could not tell a wrong setting from a tool with nothing to show. A panel
without lines now gives its reason, to people and to agents, and Operations lists the failed reads.

The SonarQube package was included seven times in `examples/tool-panels`, over the stand-in of its tool, and read
through the API and in Chromium.

| Setting | Before | Now |
|---|---|---|
| All correct, name unknown to the tool | "nothing by this name", or the address, or the account | Nothing by this name, or not shown to the portal's account |
| `url` on the tool's host, wrong path | The same | `url` does not seem to lead to SonarQube |
| `url` of a server that answers 404 with a web page | The same | The same as for a wrong path |
| Nothing listens at `url` | Could not be reached | That, and to check `url` and the network |
| A host name that does not exist | Could not be reached: DNS lookup failed | That, and to check `url` and the network |
| A token that the tool refuses | HTTP 401, and the path with the tool's own prefix | HTTP 401, the path below `url`, and to check the secret |
| A secret that is not set | "does not answer live reads in this portal now" | The connector is not running, often because a secret is not set |

No reason held the tool's host or a secret. Operations waited for a full read of each of these
connectors, which one that is read on demand never makes. It would have said that they delivered nothing.

`mise run acceptance:tool-panels` keeps the unknown name, the wrong path and the tool that is down.

## Not shown

The requests under `probe` come from each tool's reference. No real tool was asked. A server that hides one of
them behind 404 would be reported as a wrong address.

A tool that answers a refused account with an empty list still reads as "nothing to show".
