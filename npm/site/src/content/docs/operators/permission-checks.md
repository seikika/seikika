---
title: Choose who answers permission checks
description: Compare the server's own permission answers with OpenFGA's on your model, and choose which one your portal serves.
availability:
  requires: [snapshot-checks]
sidebar:
  order: 7
---

A portal with an [authorization model](/operators/access/#configure-permissions) checks every read. OpenFGA defines what the model means. The server can work out most answers itself from the relationships in the current catalog snapshot, so the first reads after a catalog change don't wait for OpenFGA.

Set `SEIKIKA_AUTHZ_CHECKS` in the server's environment and restart it to change who answers.

| Value | Who answers |
|---|---|
| Unset or `snapshot` | The server where the snapshot settles the check, and OpenFGA for the rest |
| `verify` | OpenFGA for every check. The server logs an error when its own answer would have differed |
| `openfga` | OpenFGA for every check |

The server stops at startup if the value is anything else.

## Know which checks still use OpenFGA

The server answers relations built from direct types, groups, wildcards, `or`, `and`, `but not`, other relations and `from`. OpenFGA answers more than 20 nested relations. On a portal with Postgres it also answers the checks made for actions and other writes. It answers an `and` or `but not` rule when groups that the rule depends on contain each other. If your `can_view` relation is such a rule, remove the loop between those groups to make first reads after a catalog change faster.

## Compare the two on your model

1. Start one replica with `SEIKIKA_AUTHZ_CHECKS=verify`.
2. Read the catalog through that replica as callers with different access. Include someone outside every group.
3. Search the replica's log for `disagree with OpenFGA`. No line means that both gave the same answer to every check you made.

If a line appears, set `openfga` on every replica and follow the [security policy](https://github.com/seikika/seikika/security/policy) to report the check it names.

A caller who loses access is refused by the first read of the next snapshot with any of these values.
