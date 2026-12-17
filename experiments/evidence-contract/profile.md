# Interoperability profile for draft 0

This is a private, portable subset of the [contract trial](./README.md). Implement a
producer, a reader or both. A trusted controller supplies the plan and policy.
Treat packets as untrusted. A separate ledger checks sequencing, immutable
measurements and deletion approvals across deliveries.

## Driver

Read one compact UTF-8 JSON request per line on stdin. Return one compact JSON
response per line on stdout. A process handles multiple requests. Reject a bad
request with `{"ok":false}` and continue. The controller writes the outer
request with `JSON.stringify` and unique fields. A packet wrapper has exactly
one `body` and one `signature`. Reject duplicate or extra wrapper fields.

| Operation | Request fields | Success response |
| --- | --- | --- |
| `produce` | `op`, `plan`, `index`, `captured`, `rows`, `extensions`, `privateKey` | `{"ok":true,"body":"...","signature":"..."}` |
| `read` | `op`, `plan`, `policy`, `packets` | `{"ok":true,"bodies":["..."]}` |

A producer receives valid input and a disposable Ed25519 PKCS#8 DER key. A reader
receives grants containing Ed25519 public keys in SPKI DER. Use standard padded
base64 for keys and 64-byte signatures. Never log key material. Sign the exact
UTF-8 body bytes, excluding any line terminator.

## Example plan

```json
{
  "minor": 0,
  "scope": ["tenant", "portal", "component", "connector", "account", "kind"],
  "subject": "rev",
  "task": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "delivery": "run-1",
  "generation": 1,
  "mode": "snapshot",
  "parts": [{"producer": "worker", "measurement": "job-1", "ids": ["a"]}],
  "drops": []
}
```

Hash the entire plan with SHA-256. First write the literal `seikika-trial`
followed by one LF byte. Append compact JSON of the plan with object keys sorted
lexically at every level. Keep array order. Use lowercase hexadecimal for the digest.

The controller supplies a valid plan with six scope labels, a task digest, positive
generation, and 1–32 parts of up to 1,000 unique IDs each. ID lists are disjoint.
The participants negotiate the highest common minor before signing. This profile
supports minors 0, 1 and 2.

## Packet layout

The following template shows the exact order and punctuation. Insert the selected
minor, digest, zero-based part index, capture time, rows and extension dictionary.
Preserve input row order and write row keys in the order shown.

```text
{"version":[0,0],"requires":[],"intent":"DIGEST","index":0,"status":"complete","captured":100,"rows":[{"id":"a","at":99,"value":75}],"extensions":{}}
```

Use ASCII labels matching `[a-zA-Z0-9:_.-]{1,160}`, including for both keys and
opaque values in extensions. Sort extension keys lexically, so `10` precedes `2`.
No duplicate or extra fields, whitespace, escapes or trailing newline are allowed.
Write nonnegative integers up to 9007199254740991 in ordinary decimal without
fractions, signs, exponents or leading zeroes. Booleans cannot stand in for numbers.

## Reader policy

```json
{
  "now": 101,
  "maxAge": 60,
  "minor": 2,
  "trust": [{
    "scope": ["tenant", "portal", "component", "connector", "account", "kind"],
    "producer": "worker",
    "modes": ["snapshot"],
    "key": "PUBLIC_KEY"
  }]
}
```

Reject the whole batch on any error. Check the following for every packet.

1. Require a canonical body of at most 1,048,576 bytes. Require `[0,plan.minor]`
   with a supported minor no higher than the reader's, empty `requires`, matching
   intent digest and complete status.
2. Find a grant with the exact ordered scope, the producer at the planned index
   and the selected mode that verifies the signature. Another matching grant
   may still succeed during key rotation.
3. Require one packet per planned index in any arrival order. Each shard supplies
   exactly its planned IDs once. Values are integers from 0 to 100 for `observe`,
   `snapshot` and `upsert`. For `delete` every value is null.
4. Capture and row times are Unix seconds in the inclusive interval from
   `now - maxAge` to `now`. Rows cannot postdate capture. Empty packets also
   expire. Parts sharing a producer and measurement must agree on capture time.

Return the exact original body strings in index order. The [driver](./conformance.mjs)
also verifies preservation after rejection. The [vector inputs](./vectors.json)
define values, versions and operations used for this exercise.
