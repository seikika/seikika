# Cloudflare account inventory

Use this optional package with [cloud-inventory](../cloud-inventory/README.md)
and the matching Seikika runner. The collector makes GET requests to the fixed
Cloudflare v4 HTTPS endpoint. It never fetches Worker code. The separate
[Rust connector](../../../../crates/seikika-connector-cloudflare/README.md)
can read deployment history and Cron Triggers for selected Workers.

## Select a scope

Adapt the [example plan](../../examples/cloudflare-plan.json) in a protected
directory. Replace both example account IDs and the required Worker with the
account and script you verified independently. Each scope uses a lowercase
32-digit hex ID. Set a minimum for every kind, including zero for disabled
features. A zero floor for an enabled kind still requires a successful read.
Supply the read token through CLOUDFLARE_API_TOKEN or a systemd credential
named cloudflare.token. Restrict the token to the intended accounts and zones.

| Feature | Kinds | Required reads and interpretation |
| --- | --- | --- |
| Always | account, zone | Account details and zones filtered by account. A limited token can see fewer zones |
| identity | member, role | Members and role catalog. Only accepted members yield direct shared grants |
| iam | member, permission-group, resource-group, member-policy | Permission and resource group catalogs and explicit member policies. Only accepted members with allow policies contribute these grants |
| workers | script, route | Worker metadata and routes per zone. A scriptless route has no handler |
| access | application, policy | Access apps and their embedded policies. Public self-hosted destinations use the longest matching zone suffix |
| dns | record | Records per zone. Access patterns match one DNS label at a time. Wildcard records are excluded from these joins |
| rules | ruleset, rule | Account and zone entry points and enabled execute references. Managed internals are excluded |
| kv | kv | Namespace IDs only |
| d1 | d1 | Database UUIDs only |
| pages | pages | Project IDs only. Build settings are discarded |
| queue | queue | Queue IDs only |
| durable-object | durable-object | Durable Object namespace IDs only |
| r2 | bucket | Bucket listings and both managed and custom domain settings. A public flag means a domain is enabled |

For each optional kv, d1, pages, queue or durable-object feature, add its
name to features and its minimum count under the same name. Omit its
minimum when the feature is excluded. Existing plans retain their coverage.

Use identity and iam independently or together. Selecting a feature enables the
corresponding reads. A minimum protects population. For R2 also set
`"jurisdictions": ["default", "eu"]` inside options, using exactly the
jurisdictions in scope. The supported names are default, eu, us, fedramp and
fedramp-high. Duplicate bucket names across jurisdictions remain separate.
A denied jurisdiction fails the snapshot. Choose only the ones independently
known to apply. The SDK labels the roles API deprecated. Keep role and
permission-group IDs in separate namespaces.
The same underlying permission may appear through both representations. A deny
is retained as policy evidence and never becomes a positive grant. The package
does not combine competing grants and denies into effective access.

The collector rejects wrong accounts, duplicate IDs, broken references, repeated
cursors, inconsistent totals, unsuccessful envelopes, redirects, pages over
16 MiB and missing selected reads. Each account has a 1,000-request budget and
a 12-minute deadline checked between requests. Transient HTTP failures can
retry twice. The shared host rejects input older than 15 minutes. A missing
feature is outside coverage even if a report shows its count as zero.

## Read and review

From the source checkout, with a private directory and the matching binaries
on PATH, run these commands separately. The [operations guide](../../OPERATIONS.md)
explains statuses and removal review.

```sh
umask 077
python3 -B integrations/cloud/refresh.py run --state "$STATE" --plan "$PLAN"
python3 -B integrations/cloud/refresh.py health --state "$STATE" --plan "$PLAN"
python3 -B integrations/cloud/refresh.py export --state "$STATE" --plan "$PLAN" --out "$NEW_REPORT"
```

Owner keys look like `script/telemetry-demo`, `zone/ZONE_ID` or
`bucket/default/example`. Look up the complete native key in the private
inventory. Every item has an inventoryItem relation to its CloudResource.
Follow partOf to a parent, invokes to a handler, deployment target or member
role, and matches to a DNS record or custom-domain zone. The handlers field
uses the reverse partOf edge followed by invokes. Path evidence describes
configuration. It cannot establish effective access, traffic or visibility.

## Protect the next deployment

The platform example requires observability enabled on each Worker. Review
[worker-telemetry](fragments/connector.yaml) with the platform owner.
The live rule treats missing telemetry as a finding. For a root using the
Cloudflare provider v5, set this attribute inside cloudflare_workers_script.

```hcl
observability = { enabled = true }
```

Use the protected checkout, Python 3.11+ with PyYAML and a trusted full plan
for the reviewed revision. Never give the branch the collection token. The
gate reads the scorecard directly from the package. No policy copy is needed.

```bash
set -euo pipefail
terraform show -json plan.bin | python3 -B "$TRUSTED/integrations/cloud/cloudflare_gate.py" --account "$ACCOUNT" -
```

A known disabled or absent setting fails with 1. Unknown settings, mixed
accounts, incomplete input, unsupported deployment resources and a root with
no remaining scripts require review with 2. Only 0 passes. Limit adoption to
roots whose complete Worker deployment path uses the supported resource.
External provisioners, deployment versions, targeted plans and other
providers require separate controls. Protect plan provenance and job definitions.
See the [internal exercise](../../../../experiments/cartography/READINESS.md).

## Check a Wrangler deployment

```sh
python3 -B "$TRUSTED/integrations/cloud/cloudflare_gate.py" \
  --wrangler toml --account "$ACCOUNT" --worker telemetry-demo wrangler.toml
```

```toml
name = "telemetry-demo"
account_id = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
[observability]
enabled = true
```

Use `--wrangler json` for strict JSON. Select `--environment NAME` for a
named environment and declare name, account_id and observability there.
The gate rejects ambiguous inheritance, duplicate keys, mismatched targets
and JSON with comments. Protect the expected target externally. Check every
deployable environment and the final configuration after generation. Require
exit 0 for the reviewed commit before deployment. Do not execute candidate
scripts in a job that holds cloud credentials.

## Audit team evidence

Run `python3 -B standards.py --state "$STATE" --plan "$PLAN" --policy "$APPROVALS" --out "$PRIVATE/findings.json"`
from integrations/cloud. Use a fresh single-account state with Workers selected.
Put the trusted Rust Cloudflare connector on PATH and provide the read token
only in this operator job. The audit reads current Worker schedules and
deployment metadata and includes the latest ownership and telemetry findings.

Store a separate protected policy with reviewer-approved entries for each
selected resource. This example illustrates the shape of those entries.

```json
{
  "account": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "schedules": {"telemetry-demo": {"0 * * * *": "Flush the hourly telemetry summary"}},
  "revisions": {"telemetry-demo": {"version-id": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}},
  "retentionDays": {"kv/cache-id": 30}
}
```

Approve every version in the serving deployment, including split rollouts.
Record positive retention days for each selected storage ID. A revision
mapping documents an assertion. Verify it against build provenance separately.
The retention check verifies approval only. It does not measure actual expiry.
Only the telemetry rule currently runs across live inventory, Terraform and
Wrangler. Treat the other checks as operational controls.
