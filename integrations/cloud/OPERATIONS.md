# Run a scoped inventory pilot

Start with one team, one provider scope and a question someone can independently
answer. For example, ask the payments team to identify each Service that incurs a
load balancer charge and confirm its budget. Record the account or cluster, time,
expected resources, missing permissions and owner decisions. Compare identities
and exceptions with the existing source at the same observation time. Totals alone
can conceal a missing object and an extra one.

## Choose evidence

Include [cloud-inventory](packages/cloud-inventory/README.md) once. Pick only the
sources needed for the question. The links below give concrete plans and owner keys.

| Source | Default evidence | Additional evidence | Remaining uncertainty |
| --- | --- | --- | --- |
| [Kubernetes](packages/cloud-kubernetes/README.md) | Pods, Services, service accounts, Roles and bindings including cluster kinds | Selector and direct ConfigMap read paths, budget labels | Endpoint health, network reachability, group privileges and effective credentials |
| [Cloudflare](packages/cloud-cloudflare/README.md) | Account and zones | Member roles, IAM groups and policies, Workers, Access, DNS, rules, R2 | Token visibility, inherited permissions, traffic and coverage of selected features |
| [Software](packages/cloud-software/README.md) | Local Syft, Trivy package or AIBOM report | Direct dependencies, two-hop impact, tool and model links | Producer authenticity, image joins and scanner findings |
| [AWS](packages/cloud-aws/README.md) | General-purpose S3 buckets per account | Set regions for EC2, VPC, subnet, group, instance profile and role policy paths | Inline policies, trust, policy evaluation and traffic |
| [Google Cloud](packages/cloud-gcp/README.md) | Buckets per project number | Enable IAM for direct project grants | Inherited roles, group expansion and object ACLs |
| [Azure](packages/cloud-azure/README.md) | Storage accounts per subscription | Enable IAM for role assignments | Inherited access, membership and blob visibility |

Kubernetes ran against a local API server. Cloudflare used read-only account
access for selected features. AWS, Azure and Google Cloud used simulated
responses. Syft and Trivy read the local lockfile. A working adapter needs a separate live reconciliation in
each intended environment. Conditional grants on the Google Cloud and Azure
paths stop collection. An empty direct-grant list alone cannot clear an access review.

## Collect, evaluate and retain

1. **Platform owner.** Pin the shared package and adapters to one reviewed revision.
   Keep executable paths, SDK, CLI, scope plan, floors, required IDs and owner mapping
   under separate review from incoming snapshots. Use the [adoption example](README.md#adopt-one-provider).
   Set floors from an independent inventory. Include critical IDs in every region.
   A floor of zero permits an empty kind. A caller with partial visibility can still
   satisfy a low floor.
2. **Collector.** Use an isolated read-only identity and explicit contexts. Confirm
   what each CLI can list. Use a private directory and `umask 077`. Capture to a new
   path. The host writes a private temporary file, flushes it and publishes a hard
   link in the same directory. Use a filesystem supporting hard links. Existing
   destinations are preserved. Never write directly into a filename being read.
3. **Operator.** Validate the portal and run a full report without skipped sources.
   Check scope totals, expected identities, ownership gaps and access review paths.
   For a resident source, validate the candidate first, then atomically rename it
   over the selected snapshot on the same filesystem. Keep the previous file private
   for investigation. Collection start time determines freshness. A failed capture
   never extends the previous observation's lifetime.
4. **Reviewer.** Submit the full report to the [ledger](packages/cloud-inventory/README.md).
   Archive the reviewed plan revision and policy revision with the run. Read both
   added and noLongerObserved entries. Verify removals against the provider and its
   permissions. A new resource can reuse an old name. Owner changes alone leave
   access finding keys stable.
5. **Data owner.** Restrict access to captures, reports, logs, Terraform plans,
   SQLite history and database backups. They can reveal identities, configuration
   and spending. Choose a retention period with the owner. Exclude these files
   from version control, shared job logs and public artifacts.

## Decide what a result permits

| Command | Exit 0 | Exit 1 | Exit 2 |
| --- | --- | --- | --- |
| `gate.py` | Supported evidence passes | At least one Service violates policy | Insufficient or conflicting evidence |
| `ledger.py` | Same finding keys | Added or disappeared keys, including the first observations | Rejected report or database error |

A successful `seikika report` can contain failed rules. Run the gate separately.
Treat any unexpected exit, interruption or missing output as an operational failure.
Use only a successful gate as permission to proceed in an opted-in repository.

| Symptom | First investigation | Recovery |
| --- | --- | --- |
| Scope mismatch, partial page or floor failure | Check account, selected regions, CLI permissions, pagination and recent deletes | Resolve the gap and capture again. Review genuine scope changes independently |
| Future, old or out-of-order observation | Check clock sync and job order, including slow IAM calls | Serialize publication and take a fresh snapshot. Never edit timestamps |
| Grant vanished | Inspect subject namespace, binding, role and all relevant completed kinds | Confirm a revocation at the provider. Check deletion safeguards before closing |
| Unknown gate decision | Check plan completeness, provider, unknown labels, deferred changes and unsupported resources | Resolve inputs and generate a full plan, or route the root to another review |
| Graph limit or missing computed field | Check diagnostics, fan-out and unresolved references | Narrow the question or partition the input with preserved scope. Repeat the full check |
| Changed scope set or rule semantics | Compare protected revisions and independent inventory | Archive the old ledger and start a new baseline |

## Connect a resident source

Use the [v1 connector instructions](packages/cloud-inventory/README.md#keep-an-adapter-resident)
and the [working server fixture](../../experiments/cartography/persistence.py).
Full snapshots remain the input. Require successful terminal status and fresh
completion for every relevant kind. The running server synchronizes kinds separately.
A read during refresh can combine generations. For an enforcement decision, run
the gate against one immutable snapshot or one trusted Terraform plan.

The local trial verified a single binding deletion, a server restart and a restore
against PostgreSQL. Bulk deletion safeguards can hold larger changes. Reconcile
held changes before allowing them. A restart alone cannot establish that a change
was durable. The fixture reads the stored input IDs while the API is stopped.
Its development authentication, local sockets, synthetic data and two-second
refresh are for private testing. Use authenticated access, restricted roles,
transport protection, an appropriate refresh interval and tested backups for
any shared deployment.

## Connect branch review

Use the [protected job commands](README.md#allocate-a-load-balancer-before-merging).
Inventory capture and plan generation have different privileges. Keep cloud
collection credentials out of pull request execution. Use an isolated planner with
reviewed providers, modules and narrowly scoped access. Bind its output to the
merge candidate and root. Reject targeted, stale or substituted plans. The gate
cannot establish their provenance from JSON. Evaluate every in-scope root and
require all jobs to pass. Review a deletion-only root explicitly.

Before enabling enforcement, run a failing branch, a repair and an unknown input
through the intended CI system. Protect the job definition and required check.
A checklist helps authors find the rule. It cannot enforce it. This package
does not install a workflow or change branch protection.

## Decide whether to replace a check

Compare at least two refreshes with the current check, including an addition,
an approved removal and a failed collection. Investigate every unexplained
difference by identity. Keep the existing check wherever scope, permissions,
timeliness, recovery or decision quality remain uncertain. If the pilot is
retired, disable its required check first, stop its scheduled collection, revoke
its read access and [remove its includes](README.md#adoption-and-removal).

## Publish a complete refresh

Use [refresh.py](refresh.py) on a private Linux host with the matching Seikika
binaries. Give the operator an existing private parent directory and let the
command create STATE. Use a local filesystem with locking and durable SQLite
support. Keep each state directory under one service identity. Protect the
plan and binary paths separately from the service's write access.

```sh
umask 077
python3 -B integrations/cloud/refresh.py run --state "$STATE" --plan "$PLAN"
python3 -B integrations/cloud/refresh.py health --state "$STATE" --plan "$PLAN"
python3 -B integrations/cloud/refresh.py export --state "$STATE" --plan "$PLAN" --out "$NEW_REPORT"
```

Run each command independently. Exit 0 indicates a complete refresh without
findings. Exit 1 means the inventory is available with findings. Exit 2 means
unknown, held or failed. Alert separately on findings and loss of coverage.
Do not treat fresh as a passing policy decision.

Repeat --plan once per provider. All selected providers form a single publication.
An unreadable provider blocks the group. Use separate directories and jobs where
access or failure boundaries differ. The report subprocess receives a small
environment without provider credentials. Credential-bearing collection still
requires trusted executables, isolated configuration and a protected PATH.

A successful run stores the current minimized inputs, full report, identities and
finding keys together. The database also records the last 100 attempts and their
changes. The tool uses a nonblocking process lock and a durable in-progress marker.
After interruption, failed validation or a held removal, the previous generation
remains stored. Health and export refuse it until a complete run succeeds. Data
older than 900 seconds, future observations and changed plan contents require
attention. Use separate state for a newly reviewed plan. The local database is
sensitive and unencrypted. Use protected storage, private backups and a retention
policy. Test recovery before depending on this host.

### Review disappearing evidence

The command holds disappearing record IDs, lost Cloudflare or software links and
disappearing findings. Other attribute-only changes can publish immediately.
A held run returns a review digest and exit 2. Use the following command to
write the pending identity changes privately. It also exits 2 while held.

```sh
python3 -B integrations/cloud/refresh.py review --state "$STATE" --plan "$PLAN" --out "$NEW_REVIEW"
```

Confirm the change independently against the provider, current credentials,
collection coverage and planned maintenance. If approved, use the reviewed
digest on a fresh collection. This confirmation is bound to the previous
generation and the exact recorded delta. It does not identify a reviewer.
Enforce separation of duties in the job runner. Never automate approval
from the output of the collection job.

```sh
python3 -B integrations/cloud/refresh.py run --state "$STATE" --plan "$PLAN" --approve-removal "$REVIEW_DIGEST"
```

For a lost host, restore the service account, reviewed plans, binaries and a
consistent SQLite backup into a new private directory. Take a new collection,
review any held changes and compare the exported identities with the provider
before returning the job to service. This package has no failover controller.

### Schedule a Cloudflare-only job

These are example systemd user units for a dedicated service account. They
were syntax checked locally. No service
or timer was installed. Adapt paths and run the command manually first. The
service reads a credential file provisioned by the operator and uses a dedicated
state directory. Monitor the JSON result and independently check for a missing
successful refresh. A timer alone cannot alert if the machine stops.

Save the following as inventory.service.

```ini
[Unit]
Description=Refresh the private Cloudflare inventory
After=network-online.target

[Service]
Type=oneshot
StateDirectory=seikika-inventory
StateDirectoryMode=0700
UMask=0077
NoNewPrivileges=yes
PrivateTmp=yes
ProtectSystem=strict
LoadCredential=cloudflare.token:/etc/seikika/cloudflare.token
Environment=PATH=/opt/seikika/bin:/usr/bin:/bin
ExecStart=/usr/bin/python3 -I -B /opt/seikika/integrations/cloud/refresh.py run --state %S/seikika-inventory --plan /etc/seikika/cloudflare-plan.json
TimeoutStartSec=14min
SuccessExitStatus=1
```

Save the following as inventory.timer. Set the interval to allow headroom for
capture, reporting and retries. The five-minute example assumes a small account.

```ini
[Unit]
Description=Run the private inventory check periodically

[Timer]
OnStartupSec=1min
OnUnitActiveSec=5min
RandomizedDelaySec=10s
Unit=inventory.service

[Install]
WantedBy=timers.target
```

## Monitor and recover

Use the same protected plan arguments for every command. Use a private
directory on the same host as the collector. The examples expect the cloud
directory as the working directory, with the state and backups outside Git.

```sh
umask 077
python3 -B refresh.py metrics --state "$STATE" --plan "$PLAN"
python3 -B refresh.py backup --state "$STATE" --plan "$PLAN" --out "$BACKUP"
python3 -B refresh.py restore --state "$NEW_STATE" --plan "$PLAN" \
  --from-backup "$BACKUP" --checksum "$CHECKSUM"
python3 -B refresh.py health --state "$NEW_STATE" --plan "$PLAN"
```

Record the checksum from a successful backup in a separate protected log.
It detects a changed file only when the log is trusted. Keep backups private
and encrypt the volume. Only restore a trusted file. Restore replays the
original snapshots into empty state using the current engine and plans.
It preserves observation times, so expired data cannot reset freshness.
The backup covers the last published inputs. Preserve the private SQLite
database separately for attempts and reviews. A longer outage requires
a new collection and a review against the last good inventory.

Monitor the exit status and the time since the last completed run externally.
Exit 1 reports findings. Exit 2 requires investigation. Alert on a missed
interval, a held removal, stale evidence or a failed attempt. Metrics include
the oldest observation age in seconds and totals by status for up to 100
attempts. Archive aggregate samples separately for a seven-day soak.
Verify scheduled starts, restarts, alert delivery and recovery from an
interrupted write before relying on the service.

### Audit seven days of Cloudflare refreshes

The [soak sampler](../../experiments/cartography/soak.py) runs one collection
per invocation. Use a dedicated private state directory. Set `START` once to
the Unix time of the first run and keep it fixed. Use a single-account plan
with the same features as the [SDK comparison](../../experiments/cartography/cloudflare_live.py).
The comparison covers Workers, routes, Access, identity, IAM, KV, D1, Pages,
queues and Durable Objects. It excludes DNS records, R2 and deployed rulesets.
Install the Python dependencies in the [validation notes](../../experiments/cartography/READINESS.md).
Put the CLI and its runner and assessments binaries together on PATH.

From the checkout root, schedule the first command every five minutes for
seven days. Run the second from a separate monitor and again after the cutoff.
It reads the aggregate log without a token or network access.

```sh
python3 -B experiments/cartography/soak.py --state "$STATE" --start "$START" --plan "$PLAN"
python3 -B experiments/cartography/soak.py --state "$STATE" --start "$START"
```

The first successful collection each day must match the official SDK and
restore into empty state. Keep the private database and `samples.jsonl`
together. Missing or late samples, held removals and missed daily checks
need investigation. Exit 2 signals incomplete evidence. Exit 0 during the
run only covers elapsed intervals. A full week needs 2,016 distinct successful
slots and seven verified days. A recovered run reports failed attempts even
when a retry succeeded inside the same slot. Never fill earlier slots with
a later observation. This exercise does not test delivery to an external
pager or guarantee host uptime.

## Explain a change

```sh
python3 -B graph.py --plan "$PLAN" --state "$STATE" --depth 4 \
  --out "$PRIVATE/paths.json" "$SOURCE_ID"
python3 -B graph.py --plan "$PLAN" --state "$STATE" --impact \
  --generation 7 --links "$PRIVATE/links.json" --out "$PRIVATE/impact.json" "$TARGET_ID"
```

Use the attempt number of a published refresh for a historical view.
Each refresh still lists the selected scopes in full. The store keeps
incremental changes to identities, links and findings. It reconstructs older
graphs by undoing published changes within the retained attempt window.
A held or missing generation is an error. Querying requires healthy current
state. An earlier result does not certify current access.

The result contains one shortest path per reachable ID. Traversal stops at
the requested depth (1 to 32) and fails beyond 16,384 edge visits. Impact
follows incoming links. The adjacency list includes inventory membership,
direct grant subjects and permissions, Cloudflare references and software
relationships. For cross-provider analysis pass a reviewed JSON array of
pairs of full IDs, such as `[["principal:aws/123/example","principal:gcp/456/example"]]`.
Both endpoints must exist. These directed operator links apply at query time,
including on historical views. Store the exact mapping alongside each report.
Equal display names never create a join. Use this command only with operator
access to every included record.
