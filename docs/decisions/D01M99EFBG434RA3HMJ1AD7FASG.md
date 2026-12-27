---
id: D01M99EFBG434RA3HMJ1AD7FASG
decided: 2026-12-07T23:47:24Z
---

# Approvers' forge account ids are listed in the manifest; grants keep the name binding

## Decision Outcome

**A forge that says who people are (`identity: true`) lists its approvers' account ids under
`users`, login → the numeric id the forge's `GET /user` gives. When the map is not empty,
`seikika run` refuses an identity token whose account id differs from the one listed for its
login, and refuses an approval or rejection from a login the map does not list; anyone the forge
knows may still request an action. `seikika validate` warns (`identity.approvers-by-login`) on an
identity forge with no `users`. Approval grants keep naming their child by `portal.name`
(D01M99680QC7N3B29V16ZYKJJY8); binding them to the child's repository identity or a key of its
own is not pursued now.**

1. **Logins move; ids do not.** GitHub and GitLab can give a login to another account after a
   rename or deletion. Portal identities already use numeric repository ids for this reason
   (portal-identity.md). An approver named `user:erin` in a group or an approval rule would
   otherwise be whoever holds `erin` today.
2. **In the manifest, where reviewers see it.** The map changes through the same review as the
   approval rules it protects. Trust on first use was rejected: it protects nothing on the first
   approval, and a parent on an ephemeral runner forgets what it saw. Ids as principals
   (`user:github:1234`) were rejected: they break every approval rule, group and run record.
3. **A listed map is an allowlist for approving, not for asking.** Requests are recorded and
   approved by others, so an unlisted requester gains nothing; an unlisted approver is exactly
   the case the map exists to stop.
4. **Backward compatible.** Without `users`, approvals go by login as before, with a warning, so a
   portal can adopt ids before every approver is listed.
5. **Grants: the name binding, chosen by the user.** Children choose their names, so two children
   with the same name that pin one parent's key can still accept each other's grants (threat
   model T19). The stronger bindings need a child identity that local checkouts lack, or a key per
   repository to distribute and rotate; for now the operator keeps child names unique.

## More Information

**Status:** ✅ Built: `forges[].users` in the model and schema, `seikika_exec::forge::identify`,
`seikika run --approve` and `--reject`, the `identity.approvers-by-login` warning.

**Where:** [design/forges.md](../design/forges.md) §4.6,
[design/federation-threat-model.md](../design/federation-threat-model.md) §7,
`crates/seikika-exec/src/forge/mod.rs`, `crates/seikika-cli/src/run.rs`,
`crates/seikika-model/src/validate.rs`, `scripts/gitlab-acceptance.sh` step 9
