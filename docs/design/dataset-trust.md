# Reading datasets from independent publishers

**Status — Opt-in verification in builds with `--dataset-grants`.** The box
checks [dataset v1](portable-datasets.md) for trusted, read-only jobs.
The local policy and signing profile remain [experimental](data-maintenance.md).

A central job can combine a CI inventory at `tree:a` with a sales team's SQL
snapshot at `sql:sales-15`. Each publisher signs its own manifest for a
specific reader and place in the tree. The controller must approve both
publishers and supply a trusted root digest. The parent cannot grant itself
authority over its children.

## Configure a reader

Use a protected job configuration. Authenticate the reader there and enroll
each publisher's Ed25519 public key through an independent channel. The
controller supplies all of the following.

- Local portal definitions and mappings, including the complete component
  tree and connector selection.
- The approved SHA-256 of the original root bytes, expected root state and
  maximum age in seconds. Keep the pin separate from the download.
- A private file passed as `--dataset-grants FILE`. Keep it outside the
  dataset, any origin, cache and published output. Limit it to 4 MiB.
  Only the controller can change grants, reader identity or revocations.
  Copy only detached attestations from publishers into that file.

For example, run this command against a prepared tree.

```sh
seikika report portal --tree --dataset data \
  --inputs-sha256 "$APPROVED_ROOT_SHA256" --input-state tree:a \
  --max-input-age 3600 --dataset-grants /private/controller/grants.json
```

With `--dataset-origin`, `--dataset` names a local cache. Cache entries convey
no authority. Each import reloads policy and checks all grants, signatures,
ages and local bindings before derivation. Deadlines are checked again after
all downloads. An error stops the import. No connector runs as a fallback.

Keep the controller in charge of the command line. Omitting the grants flag
selects ordinary single-operator v1 admission. It rejects a tree with
different component identities, but can still accept a uniform tree under a
single operator's pin. Require this flag in any job accepting independent
publishers, including during rollback. Never retry a failed signed read in
ordinary mode. To withdraw access, revoke the key and withdraw the root pin.

## Grant exactly the intended inputs

The following template covers one standalone records dataset. Replace the
key, signature and expiry placeholders with enrolled values. The
`expiresAt` fields are exclusive Unix seconds. The local deadline and signed
deadline may differ. The earlier one wins.

```json
{
  "format": "seikika.dataset-grants/1",
  "reader": "declared:example.org/reader",
  "revokedKeys": [],
  "grants": {
    ".": {
      "publisher": "declared:example.org/ci",
      "key": "ed25519:<64 lowercase hex characters>",
      "issuer": "ci",
      "scope": "org",
      "state": "tree:a",
      "expiresAt": 1900000000,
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
    ".": {
      "expiresAt": 1900000000,
      "signature": "<128 lowercase hex characters>"
    }
  }
}
```

The keys of `grants` and `attestations` must each match the local component
paths exactly. A full tree adds an entry to each map for every path such as
`./sales` and `./sales/eu`. Each grant has its own issuer, scope, state,
deadline and input permissions. The same publisher must use the same
enrolled key and issuer throughout the tree. Rotate keys by enrolling the
new one and putting the previous full `ed25519:…` public key in `revokedKeys`.
Use one canonical lowercase hex spelling. Reject missing or extra properties,
duplicate JSON keys and unknown formats.

For each non-child part choose one of two permissions.

| Permission | What the reader permits |
| --- | --- |
| `records[source][kind][externalId]` | Exact raw user record roster and top-level `data` keys, in any order. Each `fixed` key requires an exact string value. Use `"inventory": {}` for zero records. |
| `pins[part type][source]` | Exact approved SHA-256 of the part's original bytes. Use this for every native, assessment, publication and built-in source, including empty parts. It also works for user records. |

For example, `pins["seikika.native/1"]["."]` approves only the reviewed
native stream. Independently approve the review and publication bytes under
`seikika.assessments/1` and `seikika.publications/1` using source `.`. A
built-in such as `seikika` needs a pin under `seikika.records/1` with its
connector name as source. Observation packets still need their separate
trusted local plan. Never auto-approve part hashes from an incoming manifest.

**Scope of delegation.** The row subject is the connector's `externalId`.
A local mapping may build a different entity or relation from `data`. For
a mapping such as `'project:' + record.name`, fix `name` as in the example.
The publisher controls all other permitted field values, including entire
nested objects, and the observation timestamp within normal validation
limits. Audit mappings into users, groups, permissions and scorecards before
delegating a connector. Pin the entire part if identity, relation targets, nested fields or
other consequential inputs cannot safely vary. Check actual source freshness
and whether the intended inventory is complete before granting access.

## Produce a detached signature

Hash the original manifest bytes, including any trailing newline. Sign the
UTF-8 bytes of one compact JSON array with no trailing newline. Use the
following order and no additional whitespace.

```text
["seikika.dataset-attestation/1",digest,path,publisher,reader,ancestors,expiresAt]
```

`digest` is lowercase SHA-256 hex. The next four values are the component
path, publisher ID, reader ID and an array of enrolled publisher IDs from
root to immediate parent. The root uses `"."` and `[]`. For `"./sales"`, use
`["declared:example.org/ci"]` if that is the enrolled root. Include every
ancestor, even when two positions share a publisher. The final value is the
integer signed deadline. Changing the reader, position or forwarding route
requires a fresh signature. The digest binds issuer, scope, state, part
hashes and every other byte of the component manifest.

Here is a producer example for the standalone template using Python 3 and
OpenSSL 3. Use the publisher's protected Ed25519 PEM key. In production,
select the audience and route from publisher policy and authorize the exact
manifest before signing. Keep private keys away from readers and datasets.

```sh
python3 - <<'PY'
import hashlib
import json
import pathlib
import subprocess
import tempfile
import time

key = "/private/publisher/signing.pem"
manifest = pathlib.Path("data/dataset.json").read_bytes()
deadline = int(time.time()) + 900
payload = [
    "seikika.dataset-attestation/1",
    hashlib.sha256(manifest).hexdigest(),
    ".",
    "declared:example.org/ci",
    "declared:example.org/reader",
    [],
    deadline,
]
with tempfile.TemporaryDirectory() as tmp:
    message = pathlib.Path(tmp) / "message"
    message.write_bytes(json.dumps(payload, ensure_ascii=False, separators=(",", ":")).encode())
    signature = subprocess.check_output([
        "openssl", "pkeyutl", "-sign", "-rawin", "-inkey", key, "-in", str(message)
    ])
print(json.dumps({"expiresAt": deadline, "signature": signature.hex()}))
PY
```

Place that object in `attestations["."]`. For a tree, sign each child at
its final path, then include the exact child manifest hash in its parent's
`seikika.dataset/1` part before signing the parent. Use the raw 32-byte
Ed25519 public key in the grant. A PEM string or the entire DER public key
will fail validation.

## What the signature establishes

This is a read permission at admission time. Anyone controlling the local
file and CLI can choose another policy. The enrollment process must verify
key ownership. The reader ID comes from trusted job configuration. The CLI
does not authenticate the person at the keyboard. A grant can be replayed
until expiry or revocation. A running import uses its initial policy snapshot.

A signed route permits the indicated intermediaries. It cannot stop a reader
from copying plaintext or publishing a report. Keep datasets, caches,
child reports, HTML, JSON and other derived output inside the authorized
audience. There is no hosted write or automatic redistribution.

Publisher IDs use the [portal ID syntax](portal-identity.md). Grants do
not supply forge evidence for `portal.identity` or
`reportSources.*.publisher`. Existing bundle preflight still rejects those
configurations. Do not remove those requirements to enable this mode.

## Sources

- [Enrollment and admission](../../crates/seikika-cli/src/report/bundle/dataset/trust.rs)
- [Detached signatures](../../crates/seikika-cli/src/report/bundle/dataset/trust/signature.rs)
- [Record and part authorization](../../crates/seikika-cli/src/report/bundle/dataset/trust/checks.rs)
- [OpenSSL verification vector](../../crates/seikika-cli/src/report/bundle/dataset/trust/tests.rs)
- [CLI federation and cache tests](../../crates/seikika-cli/tests/dataset_trust.rs)
