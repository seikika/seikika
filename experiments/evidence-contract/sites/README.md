# Recover an observation at two sites

This maintainer drill exercises the [draft delivery design](../../../docs/design/evidence-contract.md)
for the box from a repository to two disposable local consumers. Run it at the checkout root using the [lab prerequisites](../README.md).

```sh
node experiments/evidence-contract/sites/index.mjs
node --test experiments/evidence-contract/sites/index.test.mjs
```

The controller feeds each site three line coverage observations. With the
standalone inputs, 82% passes the offline rule and fails the pipeline rule.
Check `values` before comparing `decisions`. Each site should report 76/82/91
even after restoring an older backup. In `revoked`, only the first decision
should change to unknown.

| Site | Reader and transport | Store | Local policy |
| --- | --- | --- | --- |
| Offline | [Node](./reader.mjs) reads a file spool | Atomic rename of one JSON journal | 80% minimum |
| Pipeline | [Python](./reader.py) receives stdin and checks signatures with OpenSSL | SQLite transaction | 90% minimum, clock 30 seconds ahead |

The [controller](./index.mjs) provides each reader with public grants, its
own three fixed observation plans and a digest per plan. Each signed draft
packet carries the digest of the input observation and one scalar row. The
out-of-band digest binds that observation digest, its Unix second and its
coverage value. A valid signature on a changed value must still fail. The
digest uses this harness's exact JSON serialization. Readers need no access
to the original report or the signing key.

Each request starts a fresh reader. The drill kills the second publication
before commit and again after commit before acknowledgement. Inspect the
assertions around each restart for missing records or duplicates. After a
quiescent restore, a gap must block the third delivery until the second is
replayed. A reader restricted to draft 0.0 can still admit the third packet
while withholding the 0.2 result. Rechecking grants and age on every read
makes direct revocation and expiry visible.

Each site should report two retries. The first recovers a lost acknowledgement.
For the second, retire the first signing key and sign the same body with the
remaining key. The reader recognizes the delivery and leaves the original
receipt untouched. Even after a restart, `retryAfterRevocation` must remain
`unknown`. A retry cannot reauthorize a revoked observation. Consumers must
check current eligibility separately from duplicate detection.

To check the site's results alongside the original HTTP drill, run the
complete rehearsal and inspect `trial:delivery-operations` in the report.
The rule should pass while `trial:delivery-adoption` stays open.

```sh
work=$(mktemp -d)
mise run rehearse:evidence "$work/report"
target/debug/seikika report "$work/report/portal" --fixtures --all
```

Both sites share a controller, machine and release process. This checks
single-writer process failures with three synthetic observations, a retained
courier copy and a trusted configuration. It leaves power loss, wholesale
rewind, concurrent file writers, independent administration, production load,
transitive revocation and erasure open. No site can grant release approval.
