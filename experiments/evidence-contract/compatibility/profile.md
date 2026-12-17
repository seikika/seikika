# Portable observations, candidate 1

One file carries one completed connector measurement. It gives a consumer
no permission to execute anything, change inventory, remove records or make
a policy decision. A consumer supplies its own trusted expectations. The
[compatibility tests](../compatibility.test.mjs) check the encoding separately.

## Encoding

UTF-8 JSON object, no BOM, maximum 32 MiB. Reject duplicate keys at every
depth, ill-formed Unicode, nesting beyond 48 containers, and numbers outside
the decimal integer range −9007199254740991 to 9007199254740991 (no negative
zero, decimals or exponents). Reject additional fields except inside data
and extensions. All fields shown below are mandatory. Member order and
insignificant whitespace are unrestricted. Preserve the exact original bytes
on relay, including whitespace. A relay may pass an opaque file on an
authorized route without interpreting it. It grants no admission.

```json
{
  "format": "seikika.observations/1",
  "requires": [],
  "extensions": {},
  "scope": "team-a",
  "portal": "example",
  "connector": "tests",
  "issuer": "ci",
  "id": "capture-1",
  "attempt": "run-15",
  "state": {"scheme": "git", "value": "revision-1"},
  "task": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "artifact": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
  "procedure": "coverage.v1",
  "observed": 1800000000,
  "records": [{"kind":"crate","externalId":"core","observed":1800000000,"data":{"hits":2}}]
}
```

- Tokens match the full ASCII pattern `[a-zA-Z0-9][a-zA-Z0-9_.:-]{0,127}`.
  Scope, portal, connector, issuer, id, attempt, procedure, state scheme,
  kind, extension names and requirements are tokens, case sensitive.
- State value and externalId are opaque strings of 1 to 1024 UTF-8 bytes
  each, without ASCII controls (including DEL). Known schemes are git,
  tree, sql, image, window and publication. Unknown scheme means unsupported.
  The operator binds the value to a specific source, such as a database and
  consistent snapshot, or a digest of effective inputs. No implicit conversion.
- Task and artifact each contain 64 lowercase hex digits (SHA-256 of the
  effective task definition and the original input to the interpretation).
  Observed times are positive integer Unix seconds. Each row time is no
  later than the capture time. Records is a nonempty array of objects,
  unique on (kind, externalId). Data is an object of connector fields.
  An envelope reader validates structure only. The consumer must also
  verify the exact expected roster, field semantics, age and authorization.
- Extensions is an object with token keys and arbitrary values within the
  encoding limits. Requires is an array of unique extension names present
  in extensions. Unknown optional extensions cannot change the interpretation
  of existing fields. A later reader must still accept every older optional
  value under that name and preserve the original bytes. Interpret an
  incompatible value only under a distinct required capability. An unsupported requirement or format is unsupported.
  A missing, empty or non-string format and a malformed known structure are invalid. Check encoding, then format,
  then structure, then requirements and scheme. Version 1 knows no extensions.

## Identities and evolution

Within (scope, portal, connector, issuer), id names immutable packet bytes.
Same id and digest is a retry. Different bytes conflict. A fresh execution
gets a new attempt even when its artifact is identical. An attempt binds the original state,
task, artifact and capture time. A new interpretation of that artifact keeps
these unchanged, uses a new id and identifies its procedure.
A correction must link its predecessor outside this profile before replacing
any decision. Quarantine conflicts. Never infer independence by counting ids.
Delivery, admission and evaluation identities belong to their respective
operators. Neither the transfer time nor a policy change resets observation age.

Do not change field meanings, units or defaults within a format. Introduce
optional metadata under extensions. A feature affecting meaning must be
required or use a new format. Never strip a requirement to appease an old
reader. Publish both representations with separate identities only when
their shared claims are true. Keep the original available through rollback.
Test retained readers and new readers against the entire corpus before
release. Keep version 1 readable throughout the supporting CLI major line,
including the 0.x line. Announce retirement at least two minor releases
ahead with an offline migration path and a verified rollback before removal.
