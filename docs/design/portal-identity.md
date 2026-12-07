# Portal Identity: A Portal Is the Repository That Defines It

*Status: proposal. Built only in a fitting, `examples/dx-federation/seikika_dx.py`, with no change
to Seikika. Open question Q23 asks whether federation adopts it. This document is about the box:
how a parent knows which portal wrote a publication. It adds no tool.*

## 1. Conclusion

A portal is defined in code, so in most organizations it is defined in one repository. That
repository can be the portal's identity, and the CI system that runs it can attest to it. GitHub
Actions signs an OIDC token for each job that asks. The token names the repository, its numeric
id, the workflow, the ref, the run and the attempt. Its audience is chosen by the job. A
publication can carry such a token whose audience commits to its own digest. Then any reader,
however the bytes travelled, can check three things against GitHub's published keys: which
repository produced the publication, from which branch and workflow, and when. The reader needs
no shared secret, no key distribution and no service of Seikika's.

| Question | Answer |
|---|---|
| What is a portal's identity? | The forge's issuer and the repository's numeric id, plus the portal name within that repository. Names are labels. GitHub reuses a name after deletion or transfer, but never an id |
| What does a publication carry? | Its bytes, a statement (`portal`, `report-sha256`, contract version) and a token whose `aud` is `seikika-dx:v1:` + SHA-256(statement) |
| What does a parent pin? | Per source: the repository id, and optionally the workflow file, the allowed refs and events, and a maximum age measured from the token's `iat` |
| What does it stop? | One portal writing as another. A branch or pull request publishing. Forged, replayed or relabelled publications. Unbounded rollback |
| What does it not stop? | Anyone with write access to a shared store deleting or reordering genuine publications. That is a rollback bounded by the maximum age, and a denial of service. Nor does it stop the holder of a shared write credential writing rows that nobody verifies |
| Where is it built? | In the DX fitting, as client-side checks over a shared database (§4), tested by `examples/dx-federation/acceptance.py` against a stand-in GitHub issuer |

## 2. The problem

[Federated storage](./federated-storage.md) §10 records that command and git sources trust their
bytes: "a command can print anything". A `digest` pins staged bytes but says nothing about who
staged them. The DX example made this concrete. Every team's workflow held one database
credential that could write every team's rows, because DX grants a DB user's scope over the whole
`custom` schema. Nothing but convention kept the payments workflow from replacing the platform
team's publication. A copied workflow with the wrong `--portal` would have done it by accident.

## 3. The proposal

**Identity from the forge.** The writer asks the forge for a token bound to the publication and
takes every identifying column from the token's claims, never from its own arguments:

| Field | GitHub claim | Why this one |
|---|---|---|
| Publisher | `repository_id` (and `repository_owner_id`) | Stable across renames. Since July 2026, GitHub's own `sub` format embeds these ids for new repositories |
| Generation and attempt | `run_id`, `run_attempt` | Unique within a repository. A re-run keeps `run_id` and raises the attempt |
| Signed time | `iat` | The only timestamp a reader can trust without trusting the store |
| Workflow, ref and event | `workflow_ref`, `ref`, `event_name` | Lets the reader allow only the main branch's reviewed workflow |

**Verification by the reader.** The reader recomputes the statement from the bytes and verifies
the token: RS256 only, a key from the issuer's JWKS, the exact issuer, and an audience equal to
the statement's digest (RFC 8725 §3.1, §3.9). It then requires each stored column to equal its
claim, and the claims to satisfy the source's pins. Expiry is not checked at read time. A token is
used as a signed statement, not as a bearer credential, so its age is checked against
`--max-age` instead.

**Ordering is the store's job.** GitHub documents `run_id` as unique within a repository, not as
increasing. `run_number` restarts when a workflow file is renamed. And `iat` is when a job asked
for its token, which can be earlier than when it wrote. The DX fitting therefore orders
publications by a sequence the database assigns under a per-portal lock. A writer refuses a run
older than one already published by the same workflow. Reordering by someone who can write the
store is a rollback that the maximum age bounds.

## 4. In the DX fitting

`seikika_dx.py` applies this over DX custom tables. The writer keys rows by
`github:<repository_id>`, so a team's workflow cannot overwrite another team's rows even with the
same portal name. The reader (`read`) and the auditor (`audit`) re-verify GitHub's signature and
every column. The database contract around it is in the
[example README](../../examples/dx-federation/README.md#the-contract): a migration ledger with
checksums, the oldest writer and reader each migration supports, versioned views and constraints.
The [research log](../research-log/2026-12-07-hardening-the-dx-federation-contract-with-repository-identity.md)
has what the acceptance script showed.

The guarantee is safety rather than security, and the README's threat table says where it stops.
The credential that writes the rows is shared, so the checks protect honest teams from each other,
and readers from anyone who edits the store. They do not stop someone who holds the credential and
skips the fitting.

## 5. Beyond DX

| Option | What changes | Cost |
|---|---|---|
| **Signed publications in Seikika's federation** | `reportSources` gains `identity: {issuer, repositoryId, workflow, refs, maxAge}`. A publication gains a detached token beside it (`report.json.token`). Parents verify as in §3 for every transport | A JWKS fetch per parent and per issuer. Forge-specific claims behind one small adapter per forge |
| **A broker that holds the write credential** | Teams send their publication and token to a small service. The service verifies, then writes. Teams never hold the database credential | One more deployable. This is the only option here that is security, not safety |
| **A single writer** | The organization's workflow fetches each team's signed `report.json` from its Pages site, verifies it and writes to the store | The parent pulls instead of the children pushing. No credential leaves the organization's repository |
| **Artifact attestations** | `actions/attest` signs the publication through Sigstore. Readers use `gh attestation verify` | Longer-lived verification than a JWKS key. Private repositories need GitHub Enterprise Cloud, and verification needs `gh` |

GitLab CI issues OIDC tokens with a configurable audience too (`id_tokens`). Its claims have not
been checked for this design.

## 6. Limits

- **Key lifetime.** A token verifies only while its key is in the issuer's JWKS. GitHub does not
  document how long a retired key stays there. A publication older than its key is refused until
  the team publishes again.
- **Token lifetime.** GitHub's documentation shows tokens valid for 5 minutes, but a token
  captured by GitHub's own debugger lived 6 hours. A stored token is a live bearer credential for
  its unique audience until it expires.
- **Undocumented claims.** `sha` and `ref_protected` appear in GitHub's examples but not in its
  claims reference, so nothing here depends on them.
- **Forge outage.** Publishing needs GitHub's token endpoint, and reading needs its JWKS. A reader
  that cannot fetch the keys refuses rather than trusts.

## Sources

- GitHub Docs, OpenID Connect reference: claims, `aud`, issuers, `id-token: write`
  (`content/actions/reference/security/oidc.md` in github/docs, read 2026-12-07).
- GitHub Docs, `run_id`: "A unique number for each workflow run within a repository"
  (`data/reusables/actions/run_id_description.md`).
- GitHub Docs, artifact attestations plans and offline verification
  (`data/reusables/gated-features/attestations.md`; `verify-attestations-offline.md`).
- actions/toolkit `packages/core/src/oidc-utils.ts`: the token request (`&audience=`, bearer
  `ACTIONS_ID_TOKEN_REQUEST_TOKEN`, response `value`).
- github/actions-oidc-debugger README: a real token with `exp - iat` = 21600 s (secondary).
- RFC 8725, JSON Web Token Best Current Practices, §2.8, §3.1, §3.9 (read from a GitHub mirror).
- RFC 8017 §8.2.2, RSASSA-PKCS1-v1_5 verification (read from a GitHub mirror).
- [federated-storage.md](./federated-storage.md) §5 (transports) and §10 (command sources trust
  their bytes).
