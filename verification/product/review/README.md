# Professional review as evidence

This local adapter uses the existing verifier. It never asks a model to infer sign-off from an essay. A designated reviewer makes one explicit choice about one decision. The signed subject is the exact file the reviewer evaluated. The request digest binds the decision, context, identity roster, clause edition, expiry and fresh challenge. The scope digest binds the original note, including its reasoning and next action.

| Reviewer choice | Measured fact | Consequence |
| --- | --- | --- |
| accept | accepted is true | Pass for this role |
| object | accepted is false | Fail even when another review is missing |
| unsure | No supported fact | Unknown |
| Missing or edited note, missing receipt or signer mismatch | No trustworthy observation for that role | Unknown |

Every assigned role must accept. The adapter requires at least two different reviewer names and keys. Assign people and validate their authority independently. Never give the author both signing keys. A key only identifies the signer that controlled it. A shared lab machine can demonstrate protocol behavior, never organizational independence.

## Operator

From the repository root, put the built seikika-verify on PATH. Each reviewer independently runs `seikika-verify keygen private.pk8` in a private location and sends only the printed public key to the operator. Build roster.json with a role per entry. Replace both placeholders with the actual 64-character lowercase hexadecimal public keys.

```json
{
  "design": {"reviewer": "design-owner", "key": "DESIGN_PUBLIC_KEY"},
  "writing": {"reviewer": "editor", "key": "WRITING_PUBLIC_KEY"}
}
```

Prepare a single file such as example.html. For multiple files review an immutable archive or an inventory of content hashes. Check all listed digests against the actual material before signing and before acting. The adapter binds only the supplied file. Choose an expiry date. The request becomes invalid at the start of that date in UTC. Use a new folder and fresh request for every decision.

```sh
review=verification/product/review/review.py
mkdir notes
python3 -B "$review" request example.html request.json roster.json \
  --decision 'Adopt this example for the English catalog' \
  --context 'Chromium, 390 and 1280 CSS px, stale and missing snapshots' \
  --expires 2030-01-01
```

Review the exact request before distributing the printed digest independently as PIN. Check the renderer, locale, widths, source, role assignment and omitted scenarios. Protect the review roster from unilateral changes. Retire earlier requests in the approval system. The CLI has no central revocation service.

## Reviewer

Verify the operator's PIN and review the request and artifact. Keep sensitive evidence in restricted storage. Cite its stable location and digest. Save the four nonblank fields in notes/design.json or the corresponding role file. Example objection follows.

```json
{
  "decision": "object",
  "evidence": "390 px missing state shows All checks passed above No results",
  "rationale": "A lead could mistake absent evidence for a successful evaluation.",
  "next": "Show that status is unknown. Repeat the missing-state test."
}
```

Sign your own note with your private key. Transfer the note and its .dsse receipt together. Each role has one fixed slot. The helper refuses to overwrite a signature. The operator must retain submission history, reject conflicting versions and reopen the decision if a reviewer withdraws consent.

```sh
python3 -B "$review" sign example.html request.json notes \
  --pin "$PIN" --role design --key /private/design.pk8
```

## Consumer

Resolve the current PIN through the trusted operator. Check the artifact, the signed notes and any recorded dissent. Reconcile the roster with the required reviewers independently of the submissions. Do not accept a claim merely because an older review exists.

```sh
python3 -B "$review" assess example.html request.json notes --pin "$PIN"
```

Exit 0 means agreement within this scope, 1 means objection, 2 means unresolved and 3 means the inputs or request cannot be used. A changed artifact, expired request or invalid operator pin requires fresh evidence. Only zero establishes agreement. The JSON lists each expected reviewer, decision basis, digest and gaps. Keep the notes alongside it. The review owner resolves objections, records any dissent and chooses whether a correction needs another trial. A deployment decision is separate. Run `python3 -B verification/product/review/test_review.py` for a complete disposable-key exercise.
