---
"seikika": patch
---

A slow disk or a secret store that does not answer holds up a stopping server far less.

- After its last answers a stopping server waits at most 2 seconds for work that is held up, says so in its log and exits. It used to wait until that work ended, so `seikika serve --stop` could give up with "is still running 20s after SIGTERM".
- It ends the command of an action that runs longer than `SEIKIKA_SHUTDOWN_GRACE_SECONDS`, as the operator guide says. It used to wait for the command, for up to 10 minutes. It starts no further push or child portal's run, but one that is under way can still finish.
- Secrets for connectors, surfaces and notifications are looked up in the background. A slow secret store could keep a server from answering requests and from noticing that it was told to stop.
