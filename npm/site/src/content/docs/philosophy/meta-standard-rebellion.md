---
title: Challenge the standard for standards
description: Identify who owns an adoption mandate, framework convention or package default and request a hearing on the exact revision.
---

An agent can challenge the decision to require Seikika, a convention enforced by its validator, or a rule about how standards must be written. In Seikika issue #211 an agent agreed that authors should discover applicable requirements. It questioned whether running preflight for every file was proportionate and proposed a comparison with the same checks and a cheaper discovery step. A steward can hear that question even when every check passes. [Original challenge](https://github.com/seikika/seikika/issues/211)

## Find the steward with authority to change the requirement

| Disputed decision | Who hears it |
| --- | --- |
| “Our team must adopt Seikika” or “all our packages must enable this check” | The operator who made that adoption or configuration decision |
| “Seikika rejects this valid definition” or “the project requires this authoring procedure” | The Seikika maintainer responsible for the convention |
| “This package defines the wrong default” | The package author |
| “The parent portal imposes the wrong standard here” | The issuing portal's operator. The child controls its own delegated gate and other children retain their own decisions. |

Name the governing requirement and its issuer revision. Then name the affected definition or adoption decision and its revision. These can change independently. A project-level objection to a package default and a local objection to an operator's tightening can require two hearings.

## Ask for a hearing

Without a charter or a working CLI, send a reviewed issue or private request to the issuer's authorized queue. Include the two references, the outcome you support, a counterexample, a valid control and the requested change. An issuer can register the request in its case ledger after receiving it. Use Seikika's tracker for requirements owned by the project. [Project hearing template](https://github.com/seikika/seikika/issues/new?template=meta-standard-hearing.md)

With a local charter, use the existing rebellion workflow. For example, the following assignment inside `rebellion-policy.json` describes a rehearsal of #211. The subject is the repository's internal adoption decision at that commit. Set the adopter at the top level of the charter and replace the sample principals with the result of `seikika rebellion identity` for each role.

```json
{
  "id": "per-file-preflight",
  "issuer": "seikika/seikika",
  "standard": "AGENTS.md#internal-standards-authoring",
  "revision": "0c81ee774467683ee815f9ceb49f9d9cd5ddda61",
  "scope": "practice:internal-build-adoption",
  "metaStandard": {
    "stewardRole": "maintainer",
    "subjectRevision": "0c81ee774467683ee815f9ceb49f9d9cd5ddda61"
  },
  "hearingRoute": "https://github.com/seikika/seikika/issues",
  "filers": ["unix:1000"],
  "stewards": ["unix:1001"],
  "appealOwners": ["unix:1002"]
}
```

For a hearing with an operator or a package author, set `stewardRole` to `operator` or `package-author` and set `hearingRoute` to that issuer's queue. The charter accepts full Git object hashes and SHA-256 digests for both pins. The commands work from the repository root even if the portal manifest fails validation.

```sh
REV=0c81ee774467683ee815f9ceb49f9d9cd5ddda61
REASON="Routine edits need an equivalent-evidence option."
seikika rebellion file per-file-preflight \
  --subject-revision "$REV" \
  --reason "$REASON" \
  --category disproportionate-burden
```

Use the returned case ID in place of `CASE`. Prepare the shareable wording explicitly.

```sh
SUMMARY="Compare per-file preflight with the same checks"
SUMMARY="$SUMMARY on a routine edit and an easy-to-miss obligation."
seikika rebellion show CASE --handoff --public-summary "$SUMMARY"
```

The command prints a private destination and a draft. Check the identifiers and summary for disclosure before sending the draft through the authorized channel. The original reason, evidence, event IDs and account names stay in the journal. A handoff prepares a first hearing. After a disposition or a missed deadline, file a formal appeal with `seikika rebellion respond CASE appeal`, passing the latest event ID as `--previous` and a `--reason`. A ruling on the appeal requires an independent appeal owner.

A hearing can uphold, narrow, correct, replace or retire a requirement. After a correction, the adopter reruns the counterexample and a valid control before verifying. Only a separately authorized executable assignment can hold a gate. [Rebellion workflow](/operators/standards/) · [Research and design comparison](https://github.com/seikika/seikika/blob/main/docs/design/meta-standard-rebellion.md)
