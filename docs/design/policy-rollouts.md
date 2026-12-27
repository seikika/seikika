# Changing the policy of a running portal

*Status: proposal for question Q25 in [questions.md](../questions.md). Nothing here is built. This is top-down
work, on the central portal, and about the box.*

## 1. Conclusion

Replace the approval of every changed manifest with a rule about direction: **a policy that this database never
served may take over, and one that was replaced may not return without an approval.** Keep today's behavior as a
setting for portals that want a person to approve each change. The owner decides, because the default would
become less strict.

## 2. What the approval does today

A database records a digest of the policy it serves. An instance with another digest serves nothing until
`SEIKIKA_REPLACES_POLICY` names the active one ([D01MARYC6RBCAS0DKXAB322W0MW](../decisions/D01MARYC6RBCAS0DKXAB322W0MW.md)).
That does three jobs at once:

| Job | How well it does it |
|---|---|
| **Direction.** An old instance that restarts during a rollout cannot take the portal back | Well |
| **Attention.** Somebody notices that who may see what can change | Poorly. The digest changes for a new title too, so the setting says nothing about access |
| **Authority.** Only the operator changes the policy | Not at all. Whoever deploys the manifest also sets the variable |

Four agents that followed the guides, each without help, stopped at it after an ordinary edit. The log and
`serve --detach` now say what to set, so they get past it sooner. They still have to do it after each edit.

## 3. Options

| Option | After an ordinary edit | An old instance restarts | A changed access model | Cost |
|---|---|---|---|---|
| A. As today | Refused until approved | Refused | Refused until approved | None |
| B. Approve only what changes access | Works for titles, display and scorecards. Refused for kinds, connectors and packages, because each can yield relationships | **Takes the portal back** unless its digest of access is the same and something else orders it | Refused until approved | A list of what cannot change access, kept right in every release |
| C. Direction from history | Works | Refused | Works, and the log says which policy replaced which | One table |
| C + B | Works | Refused | Refused until approved | Both |

**C is proposed as the default, with A as a setting** (`SEIKIKA_POLICY_CHANGES=approved`). B alone fails on
direction. C + B has the most precise prompt, but its list fails in the wrong direction: a part that is wrongly
listed as harmless changes access in silence, behind a check that people trust.

## 4. How C works

The publication that installs a policy also writes the replaced one to a table, in the same transaction:
`replaced_policy(digest, replaced_at, replaced_by)`. An instance may publish when one of these holds:

1. Its policy is the active one.
2. Its policy is not in the table.
3. `SEIKIKA_REPLACES_POLICY` names the active policy. This is the way back to an earlier version, as today.

The digest that 0.17 to 0.19 gave the same document counts as the same policy, as today.

## 5. What can go wrong

| Risk | What happens | Answer |
|---|---|---|
| Two new versions are deployed at the same time | The last to publish wins. The other is then in the table, so it is refused and cannot alternate with the winner | Deploy one at a time, as for any service |
| A build from an old branch, never deployed here, starts | It takes over. Today it is refused | The setting for portals where many people deploy. The log names both digests |
| An edit is undone | The earlier digest is in the table, so it needs the approval | The message says that this version was served before and gives the setting |
| Another portal's manifest reaches this database | Refused, because the database is bound to a portal name | Built |
| Instances of a release without the table run beside new ones | They refuse every changed policy, which is safe, and do not write to the table | The first new instance that publishes writes the policy it found |
| A restored backup lacks the newest rows | A policy replaced after the backup looks new | The restored database is a new one, and the guide starts one instance on it with the manifest of the backup. An old instance would have to be pointed there by hand |
| The table grows | One short row for each change | None needed |

## 6. The second question: do old instances stop at once?

They stop answering when the new policy is active, so a rolling update shows 2 to 3 seconds of HTTP 503 until the
load balancer leaves them. Letting them answer longer would show people what the new policy hides from them for
that time. **Keep it.** A deployment that wants no gap can have the old instance fail `/readyz` before the new
one publishes: start the new instances, wait until they report that they are prepared, then remove the old ones
from the load balancer. That needs a state between "started" and "ready", and belongs in a later proposal.

## 7. What would show that it works

- Each row of §3 and §5 as a test against PostgreSQL, with two instances of different manifests that restart in
  every order. The property: once a policy is replaced, no sequence of restarts without an approval serves it.
- The upgrade and rollback rehearsals of [operations](../../experiments/operations/README.md), unchanged.
- A fresh reader edits the manifest of a running portal and restarts it, with the guide alone.

## Sources

- [Roll out a shared policy](../../npm/site/src/content/docs/operators/access.md#roll-out-a-shared-policy-on-postgres), the guide for today's behavior.
- `Config::may_replace` in `crates/seikika-api/src/state.rs` and `PgStore::publish` in `crates/seikika-store/src/pg.rs`, read on 2026-12-27.
- The 503 during a rolling update was measured in the deployment rehearsal of 2026-12-26.
