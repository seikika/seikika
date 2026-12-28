---
id: D01MATA2FQ4JVCRSPJTVEW5AQDA
decided: 2026-12-26T23:13:16Z
---

# A detached server is started again after a crash, and `serve` creates its missing database

## Decision Outcome

**`seikika serve --detach` keeps a process beside the server that starts it again when it crashes. `seikika serve` creates the
database that its address names when the PostgreSQL server has none of that name.** This is about the box, the operator SDLC and
the top-down end.

1. **Fresh agents did both by hand.** In four portals set up by agents on 2026-12-26
   ([what they did](../research-log/2026-12-26-fresh-agents-set-up-a-portal-with-sign-in.md)), every one wrote its own restart loop. After a crash,
   a loop also left the old OpenFGA running with its database connections, once per crash.
2. **The keeper restarts only a server that has answered.** One that cannot start says why and ends, as before. A server that somebody
   stops, with `--stop` or SIGTERM, stays stopped. The pause between starts doubles from one second to a minute.
3. **The keeper hides its environment as the server does,** because it holds the database address and connectors run as the same user. It also ends what a crashed server left in its process group, such as OpenFGA.
4. **It is not a service manager.** After a reboot nothing starts it. The command says so, and the guide names systemd for that. A server run
   without `--detach`, as in a container or a service, is not affected.
5. **Only `serve` creates a database.** `token create` and every other command refuse a name that does not exist, so a mistyped address
   leaves nothing behind there. A mistyped address given to `serve` starts an empty portal, and the log warns that the database was
   created. To rule that out, give the portal a database user that may not create databases. Backstage creates its databases too.
6. **Rejected: a guard process around OpenFGA** that ends it when its server is gone. It would cover restart loops that operators write themselves, but
   adds a process to every portal, and service managers and containers already end the whole group.

## Confirmation

**Owner:** the maintainers of the CLI and the server.

**Reopen when** a portal starts empty in production because of a mistyped address, or a crash leaves a process behind
under `--detach`.

**Status:** ✅

**Where:** [detach.rs](../../crates/seikika-serve/src/detach.rs), [pg.rs](../../crates/seikika-store/src/pg.rs),
[the guide](../../npm/site/src/content/docs/operators/catalog-files.md)
