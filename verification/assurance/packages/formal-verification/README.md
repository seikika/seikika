# Check the required theorems

A successful build can omit a theorem or rely on an extra axiom. The
owner defaults to the maintainers. Include this directory as a package
and set `command` to an argument array for a trusted local producer.
Emit a result per inventory on stdout, one JSON object per line.

```json
{"type": "record", "kind": "result", "externalId": "result:healthy", "data": {"id": "healthy", "counts": {"expected": 2, "matched": 2, "problems": 0}}}
```

Count distinct required items as `expected` and the theorems with
approved dependencies as `matched`. Report exceptions as `problems`.
Restore the missing proof or remove the unapproved dependency and rerun
the proof checker. Check the expected IDs in the caller. A missing
record creates no score. The caller must verify inventory identity and
the producer's authority.
