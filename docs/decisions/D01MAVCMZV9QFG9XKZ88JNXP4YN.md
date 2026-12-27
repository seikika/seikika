---
id: D01MAVCMZV9QFG9XKZ88JNXP4YN
decided: 2026-12-27T09:17:00Z
---

# Keep the server's files from in-image connectors

## Context and Problem Statement

A connector in the image runs as the server's user. A Landlock domain already keeps it from the memory of other
processes ([D01M88668MR8K559A1NYSNQQTX0](D01M88668MR8K559A1NYSNQQTX0.md)), but every file stayed open to it: the run
records of a server without Postgres, another connector's temporary files, the portal's manifest and the Git settings
that the server's own `git` obeys. The maintainers of the connector runtime own this.

## Considered Options

- Run each connector as a user of its own. Many hosts run a container as one user without the right to change it.
- Give each connector only a list of files. Taps and commands that operators bring need libraries and settings that
  the server cannot know.
- Take away what belongs to the server and leave the rest.

## Decision Outcome

The connector's Landlock domain also has rules for files. It cannot read the state directory or the files that give
the server access to a secret store. It can read, but not change, the portal, the package cache, the directories of
programs and the user's Git and SSH settings. It gets a temporary directory of its own, which goes when it stops. What
the operator's manifest names for a connector inside the state directory or as a directory of the portal stays
the connector's, such as the clones of child portals.

This holds for a shared server. In `dev` mode connectors work in the operator's own checkouts and keep every file.
`SEIKIKA_CONNECTOR_FILES` sets it to `protected` or `open` for either.

## Consequences

Landlock gives rights to a directory with everything in it. So a connector cannot add files directly to a directory
that holds a protected one, such as the parent of the state directory or the user's home. It can use the directories
beside it. An action whose journal is there fails before it sends anything and says that it could not write.

Before Linux 6.2 Landlock cannot forbid cutting a file short, so there the connectors keep every file, and the log
says so at the start. Other files that the server's user can read, and the network, stay open. A connector
that must not have them runs remotely.

## Confirmation

`a_connector_keeps_its_own_files_and_not_the_servers` in `crates/seikika-api/src/confine/files.rs` tries each kind of
access with and without the rules. The acceptance scripts pass with `SEIKIKA_CONNECTOR_FILES=protected`. Reopen this
when a connector needs a protected file, or when connectors run as another user than the server.

Details: [connector-control.md](../design/connector-control.md).
