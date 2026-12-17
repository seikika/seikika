// Every cell describes a bounded question. A passing check never promotes a
// draft, and a test performed on one format cannot qualify a different one.
export function qualify({ candidate, designs, cases, sites, interop, model, scenarios, recovery, shadow }) {
  const rows = []
  function check(key, title, dimension, exercised, detail) {
    rows.push({ name: key + '-' + dimension.toLowerCase(), title, dimension, exercised: Boolean(exercised), detail })
  }
  const all = designs.length === 4 && cases.length >= 14 && designs.every(d => d.roundTrips === cases.length)
  const retained = designs.filter(d => d.reproject)
  const signed = designs.find(d => d.signed)
  const hybrid = retained.find(d => d.parserFree)
  const recovered = sites.length === 2 && sites.every(s => s.crashes === 2 && s.replayed === 1)
  const groups = [
    ['observation', 'Immutable observations', [
      [all, 'All four readers preserve the expected facts and distinguish retries from conflicting observations.'],
      [candidate?.pairs.length === 4 && candidate.rejections >= 88 &&
        candidate.pairs.every(p => p.exchanged === 6 + candidate.captured),
        'Exchange the same two observation schemas between Go and Python in both directions. Reject unsupported upgrades.'],
      [all && shadow.length === 5 && cases.length === 19, 'Replay the five verified pilot receipts through every design.'],
      [all && designs.every(d => d.correction.executions === 1 && d.correction.oldReader === 'unknown'
        && d.correction.original === 'pass' && d.correction.revised === 'fail' && d.correction.afterWithdrawal === 'unknown'),
        'Replay a correction under two derived schemas. Count one execution and withhold both verdicts if the parent is withdrawn.'],
      [false, 'Qualify both the producer and the interpreting code. Either can reverse a decision.'],
    ]],
    ['native', 'Native replay', [
      [retained.length === 2 && retained.every(d => d.checkedRead === 'verified'),
        'Native and hybrid readers can recover the original line counts.'],
      [false, 'Recompute the same derived values with independent native parsers on multiple dialects.'],
      [hybrid?.badRead === 'mismatch' && hybrid.afterExpiry === 'unknown',
        'The hybrid reader detects a false claim with a second calculation and withholds verification after expiry.'],
      [false, 'Reproduce a historical decision under the original parser after a breaking change.'],
      [false, 'The local archive denies access and removes withdrawn files. Verify consent and erasure across all copies.'],
    ]],
    ['signature', 'Signed claims', [
      [false, 'Even a verified signer can supply the wrong coverage. Require evidence for the transformation.'],
      [false, 'Verify the predicate with independently released DSSE clients.'],
      [false, 'Demonstrate issuer enrollment, delegated rotation and recovery on deployed infrastructure.'],
      [false, 'Negotiate a predicate upgrade across old and new clients.'],
      [signed?.name === 'Attestation' && signed.wrongFacts,
        'The attestation reader rejects the wrong Ed25519 key while exposing a false claim signed by the right key.'],
    ]],
    ['delivery', 'Draft delivery', [
      [scenarios.length === 14 && model.sequences >= 100000, 'Replay the topology traces and bounded state model.'],
      [interop.matrix.length === 20 && interop.minors.length === 3,
        'Cross five writers with four readers on three test minors of the separate scalar draft.'],
      [recovered && recovery.backupRestored && recovery.oldReaderRecovered,
        'Recover the loopback store and two single-writer sites after interruption.'],
      [recovered && sites.every(s => s.gaps === 2 && s.accepted === 3),
        'Resume under a restricted reader after a draft upgrade, gap and restore.'],
      [recovered && sites.every(s => s.retryAfterRevocation === 'unknown'),
        'A new signature on a retry leaves the revoked result unavailable at both sites.'],
    ]],
  ]
  const dimensions = ['Semantics', 'Interoperability', 'Operations', 'Evolution', 'Security']
  for (const [key, title, questions] of groups) {
    questions.forEach(([ok, detail], i) => check(key, title, dimensions[i], ok, detail))
    check(key, title, 'Adoption', false, 'Two independent operators must review live shadow results and recovery.')
  }
  return rows
}
