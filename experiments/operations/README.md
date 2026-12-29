# Operations rehearsal

*Maintainer SDLC, about the box. Deterministic: no agent takes part.*

**Question.** What do a portal's readers and its operator see when production goes wrong: the
database goes away, the process is stopped, clients misbehave, months of changes pile up, or a
backup has to be restored?

`rehearse.py` serves the catalog and the authorization model of the
[Backstage comparison](../backstage-compare/README.md) from a release build, breaks one thing at a
time and measures it. The bars below were set before the first run, except `two_instances`, which was added
after a load test found that fault. [Results](RESULTS.md) · Design:
[history](../../docs/decisions/D01MARYC7RH0AF66Y1XAKZE0K30.md),
[maintainer SDLC](../../docs/design/maintainer-sdlc.md)

| Check | What it does | Bar |
|---|---|---|
| `stop` | SIGTERM while 8 clients read and 4 wait for a slow answer | No request that was sent goes unanswered; the process ends within 10 s |
| `postgres_down` | Postgres crashes and returns after 6 s | Every failed read is a 503 with `Retry-After`; none takes over 3 s; reads work within 5 s of its return; `/healthz` stays 200 |
| `postgres_frozen` | The database host stops answering for 12 s, with its connections open | The same |
| `postgres_read_only` | A failover leaves the portal on a read-only standby | Reads go on; a write gets a 503 with `Retry-After` |
| `openfga_killed` | The authorization process dies while it answers every check | Failed reads are 503s; none takes over 5 s; all succeed 10 s later |
| `slow_clients` | 1,500 connections never finish their request | Others read with a p95 of at most 50 ms; the slow ones are let go within 60 s |
| `two_instances` | Clients read from two instances on one database while the catalog changes twice a second | Every read is answered with 200, within 2 s |
| `growth` | 2,000 small changes, one after another | At most 1,000 rows of history stay in `input_versions` and in `snapshots`; memory in the second half peaks at most 15% over the first |
| `restore` | `pg_dump` while the portal is written to, restored for a new instance | The same catalog, and an issued token still works |
| `upgrade` | The previous release's database under this build, then the previous release again | Each serves the same catalog and accepts writes |
| `signals` | A scrape of `/metrics` after traffic | It answers four questions: requests by status, their latency, use of the database pool, failed publications. The lag of a portal with nothing to publish stays under 2 s |

## Run it

It needs Linux, the Postgres 16 server programs, a release build and OpenFGA.

```sh
cargo build --release -p seikika-cli
SEIKIKA_OPENFGA_BIN=/path/to/openfga python3 rehearse.py --previous /path/to/0.19.0/seikika --out results.json
```

Name checks to run only those. The exit status is 1 when a bar is missed.

`upgrade_policy.py` upgrades five portals from each release that you name with `--previous`. The same files
must become ready without a setting. A changed policy must take over by itself, and the
replaced one must stay away. With `SEIKIKA_POLICY_CHANGES=approved` it must wait until exactly the active one is approved.

```sh
SEIKIKA_OPENFGA_BIN=/path/to/openfga python3 upgrade_policy.py --seikika ../../target/release/seikika \
  --previous /path/to/0.17.0/seikika --previous /path/to/0.19.0/seikika
```
