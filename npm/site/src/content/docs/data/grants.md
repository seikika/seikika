---
title: Dataset grants and detached signatures
description: Look up the grant file, Ed25519 signing bytes, raw record permissions and checks for federated dataset reads.
availability:
  requires: [distributed-inputs]
---

A publisher signs a component digest and its delivery terms in a separate file called an **attestation**. The reader decides which claims the publisher has authority to make. Those limits form a **grant**.

Pass `--dataset-grants FILE` with `--dataset` to enforce the reader's local grants on each component.

The `seikika.dataset-grants/1` policy and signing profile are experimental.
[Dataset v1](/data/formats/) stays the interchange format. Check
`seikika report --help` or the [CLI reference](/start/cli/) for support.
For setup, [verify independent publishers](/data/trust/).

The reader still requires `--inputs-sha256` for the root manifest,
`--input-state` for the root state and `--max-input-age` in positive
seconds. Without grants, one operator approves the entire tree and
component identities must match the root. A uniform tree can pass that
check without any publisher signatures.

## File shape

Supply a private, regular JSON file up to 4 MiB. Keep it outside the dataset,
directory origin, cache and public outputs. Use no symbolic or hard links.
All properties shown below are required. Extra properties, duplicate keys
and mismatched paths fail the read.

This template covers one standalone inventory at the root (`.`) with no
other parts. Replace the public key, signature and both zero deadlines
before use. The template cannot authorize the [Sales tree](/data/trust/).

```json
{
  "format": "seikika.dataset-grants/1",
  "reader": "declared:example.org/reader",
  "revokedKeys": [],
  "grants": {
    ".": {
      "publisher": "declared:example.org/sales",
      "key": "ed25519:PUBLIC_KEY_HEX",
      "issuer": "sales",
      "scope": "team",
      "state": "sql:sales-15",
      "expiresAt": 0,
      "records": {
        "inventory": {
          "project": {
            "project:api": {
              "fields": ["name", "tier"],
              "fixed": {"name": "api"}
            }
          }
        }
      },
      "pins": {}
    }
  },
  "attestations": {
    ".": {"signature": "SIGNATURE_HEX", "expiresAt": 0}
  }
}
```

`grants` and `attestations` each require exactly one entry per local
component path. Use `.` for the root. Join component keys with `/` to form
a path. For example, `./sales/eu` contains the keys `sales` and `eu`.
An individual key cannot contain `/`.

The [two-publisher example](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py#L176-L208)
uses `.` and `./sales` in both maps. Sales needs its own grant and signature
even though the parent signs a manifest containing the Sales digest.

### Identity and deadlines

| Field | Accepted value |
| --- | --- |
| `reader` and `publisher` | Stable IDs. The controller authenticates both parties. |
| `key` | `ed25519:` followed by 64 lowercase hex digits encoding the raw 32-byte public key. Strip the public key container. |
| `revokedKeys` | Array of keys in the same format. Any enrolled key on the list stops the read. |
| `issuer` and `scope` | Exact manifest values. Each starts with an ASCII letter or digit and allows ASCII letters, digits and `_.:-` up to 128 characters. |
| `state` | Exact `scheme:value` up to 1,024 bytes, with no control characters and a nonblank value. Schemes are `git`, `tree`, `sql`, `image`, `window` and `publication`. |
| `expiresAt` | Exclusive deadline in whole Unix seconds. The controller sets the grant deadline. The publisher signs the attestation deadline. |
| `signature` | 128 lowercase hex digits encoding the raw 64-byte Ed25519 signature. |

One publisher uses one key throughout the tree. One key can represent only
one publisher and issuer pair.

Write each ID as `provider:authority/subject`. The [ID parser](https://github.com/seikika/seikika/blob/main/crates/seikika-identity/src/lib.rs)
accepts ASCII. The provider starts with a lowercase letter and permits
lowercase letters, digits and hyphens up to 40 characters. The authority
permits lowercase letters, digits and `.-:` up to 253 characters. The subject
permits letters, digits and `._-` up to 200 characters. All three are required.

## Part permissions

Each part except a child manifest must match exactly one permission.
The reader rejects missing and unused permissions.

| Part | Permission |
| --- | --- |
| User connector records or observation packets | Delegate raw fields in `records` or approve exact bytes in `pins`. |
| Reserved or built-in connector | Pin the part even when empty. |
| Native fields, assessments or public receipts | Pin each part under source `.`, including empty parts. |

### Raw fields

Use `records[source][kind][externalId]` for each raw subject. List every
expected subject once. Use `"inventory": {}` for zero records. A listed
kind requires at least one subject.

- `fields` lists the exact set of top-level `data` keys. Missing, extra
  or duplicate names fail the check.
- `fixed` maps field names to required string values. Use `{}` when no
  values are fixed.

For `project:api` above, the publisher must supply `name` and `tier`.
The grant fixes `name` to `api` and lets the publisher choose the tier.
The publisher controls other permitted values, including nested objects
and valid observation times. Review how your portal maps raw fields
to entities and permissions.

### Exact bytes

`pins[partType][source]` specifies the approved lowercase SHA-256 digest
of the original bytes. Omit empty groups. For example, the reserved
`seikika` connector uses `pins["seikika.records/1"]["seikika"]`.
A complete snapshot requires `seikika.native/1`, `seikika.assessments/1`
and `seikika.publications/1` under `pins`, each with source `.`.
The [fixture's grant builder](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py#L90-L114)
copies digests from its own manifests. In your policy, approve each
digest independently of the download.

Observation packets still need their trusted `--dataset-plan`. Grants
supply no evidence for `portal.identity` or `reportSources.*.publisher`.
The reader rejects portals with those requirements.

## Signature bytes

Sign one compact UTF-8 JSON array with Ed25519. Use these seven elements
in order, with no extra whitespace or trailing newline. Leave forward
slashes and non-ASCII characters unescaped.

```text
["seikika.dataset-attestation/1",digest,path,publisher,reader,ancestors,expiresAt]
```

`digest` is a string containing lowercase SHA-256 hex over the original
component manifest bytes, including any final newline. `path`, `publisher`
and `reader` are strings. `ancestors` lists publisher IDs from the root
through the immediate parent, retaining repeats. The root uses `[]`.
For `./sales` under `declared:example.org/ci`, use
`["declared:example.org/ci"]`. The last element is the integer attestation
deadline. See the [signing implementation](https://github.com/seikika/seikika/blob/main/examples/input-workers/sign.py)
for byte encoding.

The signature covers the component digest and these delivery terms.
The local grant, its deadline and the revocation list remain under the
reader's control. A signed audience alone cannot authenticate a reader
or prevent someone from copying the bytes.

## Refusals

Every component must be within the maximum age from its own `createdAt`.
Future times fail. The earlier grant or signature deadline applies.
The reader rechecks deadlines after downloading the tree. On refusal
the report exits 2 without falling back to live collection. Already
verified bytes may remain in the private cache. See the
[reader checks](https://github.com/seikika/seikika/tree/main/crates/seikika-cli/src/report/bundle/dataset/trust)
and [recovery steps](/data/diagnose/).
