---
id: D01M8VTR44WHRZXHKDKCWYZ7JP0
decided: 2026-12-02T16:54:00Z
---

# Secrets stay in memory: no file backend

## Decision Outcome

Seikika resolves `${secret:…}` from `SEIKIKA_SECRET_<NAME>` environment variables and
configured secret managers only. It reads no secret from a file. `SEIKIKA_SECRETS_DIR` and a
configured `{type: file}` backend are refused, and `seikika serve` stops with the reason before
any connector starts.

In-image connectors run as the server's user. The server already clears each connector's
environment, sends it only its own resolved configuration over the control channel, and
confines it from other processes' memory and environment
([D01M88668MR8K559A1NYSNQQTX0](./D01M88668MR8K559A1NYSNQQTX0.md)). A mounted secrets directory
was the one remaining path: every connector could open every file in it, including other
connectors' credentials. Removing the file backend closes that path instead of adding file
rules to each connector's Landlock domain, which would still leave the secrets on disk.

## Consequences

Operators on a platform that mounts secrets as files expose each one as an environment variable
instead. Narrows [D01M8174KFJCBKKG37B9SS8P9RF](./D01M8174KFJCBKKG37B9SS8P9RF.md). See
[secret vault](../design/secret-vault.md).
