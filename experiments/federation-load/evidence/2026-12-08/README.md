# Federation capacity evidence, 2026-12-08

These compact records preserve the Codex Cloud results in the checkout.
Machine, build, profile and workload provenance are inside the original
`results.json` contents, saved here with descriptive names.

| Evidence | Contents |
| --- | --- |
| [catalog-scale.json](catalog-scale.json) | Longer live survey with oha, browser grid and Lighthouse results through the first publication rejection. |
| [catalog-publication-bracket.json](catalog-publication-bracket.json) | Short follow-up at 1,568 and 1,584 rows and the link that refused the report. |
| [catalog-smoke.json](catalog-smoke.json) | Passing smoke reference and source of calibration measurements. |
| [catalog-ratchet.json](catalog-ratchet.json), [repeat](catalog-ratchet-repeat.json), [calibrated replay](catalog-ratchet-calibrated.json) | Same-binary comparisons with the initial false alarms and the passing calibrated replay. |
| [postgres-capacity.json](postgres-capacity.json) | Four-tier native PostgreSQL run through 524,288 wide records. |
| [postgres-boundaries.json](postgres-boundaries.json) | 32/64/96-client replay and adjacent accepted/rejected JSONB values. |
| [postgres-pilot.json](postgres-pilot.json), [corrected pilot](postgres-pilot-v2.json) | Failed pgbench placeholder probe and successful validation after correcting it. |
| [Diagram](federation-bandwidth.png), [editable source](federation-bandwidth.md) | Where the bytes move and which limits were measured. |
| [vendor-sources.json](vendor-sources.json), [checksums.json](checksums.json) | Attempted primary URLs, HTTP outcomes and hashes of retrieved documents and preserved evidence. |

Verify the checked-in evidence from the repository root.

```sh
python3 - <<'PY'
import hashlib
import json
from pathlib import Path

root = Path("experiments/federation-load/evidence/2026-12-08")
checksums = json.loads((root / "checksums.json").read_text())
for name, expected in checksums.items():
    if hashlib.sha256((root / name).read_bytes()).hexdigest() != expected:
        raise SystemExit(f"Checksum mismatch for {name}")
print(f"Verified {len(checksums)} evidence files")
PY
```

The full archive is named `seikika-federation-research-2026-12-08.tar.gz`. Its
`runs/` directory contains the native oha, Lighthouse and pgbench records
and cluster/portal logs. Its `vendor-sources/` directory contains the original
successful downloads and retrieval receipt. Its `checkout-overlay/` directory
contains the harness, workflow and research entries at their repository paths.

The archive is a workspace deliverable. The compact evidence, source receipt
index and reproduction instructions travel with this checkout.
[Initiative handoff](../../../../docs/research-log/2026-12-08-federation-performance-initiative-handoff.md)
