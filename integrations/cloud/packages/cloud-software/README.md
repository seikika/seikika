# Software inventory from local reports

The software package reads fresh local JSON reports and uses the shared
[scope and ownership model](../cloud-inventory/README.md). The collector does
not execute a scanner. Put one complete, atomically published file named
`SCOPE.json` per scope in a private absolute directory named by
SEIKIKA_SOFTWARE_DIR. The example below reads checkout.json.

```json
{
  "provider": "software",
  "scopes": {
    "checkout": {
      "options": {"format": "syft", "source": "/srv/scans/checkout"},
      "minimum": {"components": 1, "links": 0},
      "owners": {"pkg:cargo/example@1.0.0": "group:checkout"}
    }
  }
}
```

The source string must match the actual producer field exactly. Protect
floors, owners and the report directory independently of application changes.
Run [refresh](../../OPERATIONS.md) immediately after generation. File modification
time must be within 900 seconds and the report may be at most 64 MiB. A digest
records the received bytes. Neither the digest nor the modification time
authenticates the build. Bind the artifact to the revision in a trusted job.

| Format | Source and identities | Relationship handling |
| --- | --- | --- |
| syft | Native JSON source.name and unique package URLs | dependency-of points from a dependency to its consumer. Reverse it to get dependsOn |
| trivy | SchemaVersion 2, ArtifactName, a single result with Packages and unique package URLs | Resolve DependsOn package IDs within the result |
| aibom | One aibom_analysis.sources entry with explicit component instance IDs | Preserve USES_MODEL, USES_TOOL, EXPOSES_TOOL and CUSTOM as separate relations |

Use separate scopes for each scan. A component has a link to the inventory
item that carries its owner. The references and transitive fields walk one
and two package edges. Multiple paths can lead to the same component. The
software-graph check rejects unresolved counts and unavailable traversals.
Duplicate or unresolved IDs, unsupported AI links, empty component sets and
multiple Trivy targets stop the refresh. Trivy findings and fixes, image
digest joins, AI type/name inference and publication to object storage are
outside this reader.

For a credential-free example run `python3 -B experiments/cartography/software.py`
with the [tested scanner versions](../../../../experiments/cartography/READINESS.md)
and Seikika on PATH. The fixture scans a temporary copy of Cargo.lock, compares
each imported package and direct edge with the lockfile and checks every
component through a fresh portal. It uses synthetic owners only for this test.
