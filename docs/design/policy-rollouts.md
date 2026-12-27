# Changing the policy of a running portal

*Status: built, option C of §3 ([D01MATQ2K6AEKJG40KF302TC2YC](../decisions/D01MATQ2K6AEKJG40KF302TC2YC.md)). §6 is
open (Q25 in [questions.md](../questions.md)). This is top-down work, on the central portal, and about the box.*

## 1. Conclusion

The rule is about direction: **a policy that this database never served may take over, and one that was replaced
may not return without an approval.** `SEIKIKA_POLICY_CHANGES=approved` keeps the stricter rule of 0.20, for
portals that want a person to approve each change.

## 2. What the approval did

A database records a digest of the policy it serves. Until 0.20, an instance with another digest served nothing
until `SEIKIKA_REPLACES_POLICY` named the active one ([D01MARYC6RBCAS0DKXAB322W0MW](../decisions/D01MARYC6RBCAS0DKXAB322W0MW.md)).
That did three jobs at once:

| Job | How well it does it |
|---|---|
| **Direction.** An old instance that restarts during a rollout cannot take the portal back | Well |
| **Attention.** Somebody notices that who may see what can change | Poorly. The digest changes for a new title too, so the setting says nothing about access |
| **Authority.** Only the operator changes the policy | Not at all. Whoever deploys the manifest also sets the variable |

Four agents that followed the guides, each without help, stopped at it after an ordinary edit.

## 3. Options

| Option | After an ordinary edit | An old instance restarts | A changed access model | Cost |
|---|---|---|---|---|
| A. As in 0.20 | Refused until approved | Refused | Refused until approved | None |
| B. Approve only what changes access | Works for titles, display and scorecards. Refused for kinds, connectors and packages, because each can yield relationships | **Takes the portal back** unless its digest of access is the same and something else orders it | Refused until approved | A list of what cannot change access, kept right in every release |
| C. Direction from history | Works | Refused | Works, and the log names both policies | One table |
| C + B | Works | Refused | Refused until approved | Both |

**C is the default, with A as a setting.** B alone fails on
direction. C + B has the most precise prompt, but its list fails in the wrong direction: a part that is wrongly
listed as harmless changes access in silence, behind a check that people trust.

## 4. How C works

`seikika.served_policies` has the digest of each policy that the database served. The publication that installs a
policy adds it, in the same transaction and under the publication lock. An instance may publish when one of these
holds:

1. Its policy is the active one.
2. `SEIKIKA_REPLACES_POLICY` names the active policy, or the active digest is the one that 0.17 to 0.19 gave this
   same policy.
3. No digest of its policy is in the table or in a stored snapshot.

The table has what was *served*, not what was *replaced*. When an operator goes back to a release that does not
know the table, that release replaces a policy and records nothing. Instances of the replaced one may still run,
and would take the portal back if only a recorded replacement stopped them. The stored snapshots cover what such
a release served itself.

## 5. What can go wrong

| Risk | What happens | Answer |
|---|---|---|
| Two new versions are deployed at the same time | The last to publish wins. The other was served, so it is refused and cannot alternate with the winner | Deploy one at a time, as for any service |
| A build from an old branch, never deployed here, starts | It takes over | The setting for portals where many people deploy. The log names both digests |
| An edit is undone | The earlier version was served, so it needs the approval | The log says that and gives the setting |
| Another portal's manifest reaches this database | Refused, because the database is bound to a portal name | Built |
| Instances of a release without the table run beside new ones | They refuse every changed policy, which is safe, and do not write to the table | The stored snapshots count too, and each new policy adds them to the table |
| A restored backup lacks the newest rows | A policy served after the backup looks new | The restored database is a new one, and the guide starts one instance on it with the manifest of the backup. An old instance would have to be pointed there by hand |
| The table grows | One short row for each change | None needed |

## 6. The second question: do old instances stop at once?

They stop answering when the new policy is active, so a rolling update shows 2 to 3 seconds of HTTP 503 until the
load balancer leaves them. Letting them answer longer would show people what the new policy hides from them for
that time. **Keep it.** A deployment that wants no gap can have the old instance fail `/readyz` before the new
one publishes: start the new instances, wait until they report that they are prepared, then remove the old ones
from the load balancer. That needs a state between "started" and "ready", and belongs in a later proposal.

People and the command line do not see the gap. The portal page and the `seikika` read commands ask again for up
to 5 seconds when an instance answers `snapshot-not-ready`, over a connection that can reach another instance. A
script gets the 503 with `Retry-After`.

## 7. What shows that it works

- `crates/seikika-store/tests/served_policies.rs`, against PostgreSQL: once a policy is replaced, no order of
  restarts without an approval serves it, also with eight new ones that race and an older release in between.
- M3 rolls out a changed access model and restarts an instance of the replaced one. M2 does a rolling upgrade
  with three instances.
- `upgrade_policy.py` in [operations](../../experiments/operations/README.md), from published releases.
- Not done yet: a fresh reader edits the manifest of a running portal and restarts it, with the guide alone.

## Sources

- [Roll out a shared policy](../../npm/site/src/content/docs/operators/access.md#roll-out-a-shared-policy-on-postgres), the guide for today's behavior.
- `AppState::why_not_replace` in `crates/seikika-api/src/state.rs` and `PgStore::may_replace` in `crates/seikika-store/src/pg.rs`.
- The 503 during a rolling update was measured in the deployment rehearsal of 2026-12-26.
