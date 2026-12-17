# Immutable observation candidate

This maintainer experiment tests semantics for the box between a repository
and another reader. It confers no public compatibility or admission rights.
The following is the entire brief for an independent implementation.

## Exchange

Read one trusted test request per line on stdin. Write one compact JSON
object per line on stdout. Continue after errors. The only requests are

- `{"op":"write","max":2,"value":OBJECT}` returns `{"packet":STRING}`.
- `{"op":"read","max":2,"packet":STRING}` returns `{"value":OBJECT}`.

Return exactly `{"error":"invalid"}` on malformed or unsupported values,
packets, versions or requests. The harness supplies ordinary JSON requests
without duplicate keys, under 16 KiB. Reject extra request fields. The
packet inside the request is **untrusted**. Reject any packet outside 1 to
2048 ASCII bytes. Packet bytes must match the exact compact JSON encoding
below, fields in displayed order, no whitespace or escapes. Reject duplicate
fields, alternative number spellings and any other encoding. Writer input
object order does not matter. Writers must validate all fields before encoding.
Numbers are JSON integers in ordinary decimal notation. Harness request
numbers use that spelling. A boolean is never an integer.

## Record

```json
{"version":1,"source":"ci","id":"run-1","subject":"crate:sample","revision":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","observed":1780000000,"task":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","native":"cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc","procedure":"dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd","kind":"coverage","facts":{"hit":76,"total":100}}
```

All fields are mandatory. Reject every unknown field at every level.
The reader and writer each have a capability ceiling `max`, integer 1 or 2.
Accept only integer `version` 1 or 2 at or below that ceiling. Never silently
drop fields, downgrade or upgrade a packet.

- `source`, `id` and `subject` are opaque strings of 1 to 128 characters,
  each from ASCII letters, digits and `._:-`. Source identifies an issuer
  namespace. The subject is an observed resource in a checkout.
- `revision` is a 40-character lowercase hex Git commit.
- `observed` is the capture time in whole Unix seconds, 1 through 4102444800.
- `task`, `native` and `procedure` are each 64 lowercase hex characters
  representing SHA-256 of task identity, original material and interpretation
  procedure respectively. No content fetch or signature is implied.
- `kind` is exactly `coverage` or `findings`. All counts below are integers
  in 0 through 1000000000 inclusive. Facts have exactly these fields in order.

| Version | Kind | Facts example | Additional constraints |
| --- | --- | --- | --- |
| 1 | coverage | `{"hit":76,"total":100}` | Lines. Total positive and hit at most total. |
| 2 | coverage | `{"hit":76,"total":100,"files":4,"unit":"line"}` | Same plus positive files at most total. Unit exactly line. |
| 1 | findings | `{"count":0}` | Number of findings. |
| 2 | findings | `{"count":0,"scanned":4,"complete":false}` | Scanned subjects positive. Complete is a boolean. |

## Interpretation outside the codec

In one authorized scope the pair (source, id) identifies an immutable event.
Identical retries count once. Changed content, even a changed version, conflicts.
A new run gets a fresh ID even when bytes match. A derived correction needs
a distinct event with an explicit relation to the original. That relation
is outside this subset. Packet identity alone cannot establish run independence.

A reader may evaluate a supported projection only with the expected subject,
revision, source, procedure, task, age, inventory and trust. Version 1 does
not claim a file count or scanning completeness. Missing or incomplete
evidence is unknown for a policy requiring it. A zero finding count cannot
authorize replacing inventory or deleting records. No policy verdict,
scheduling request or authority travels in this encoding.
