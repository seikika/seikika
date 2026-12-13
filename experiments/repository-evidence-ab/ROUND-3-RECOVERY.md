# Round 3 provider recovery

One participant session returned a provider HTTP 404 before submitting its
report. The failure was observed before judging. Complete the original round
and retain the infrastructure error under its registered decision rules.

For a separate sensitivity comparison, replay one full four-arm block for every
original block with a participant infrastructure error. Use a fresh allocation,
the same frozen inputs, and the same blind judgment procedure. Freeze the
original-to-replacement block map before replacement sessions begin. Use the
replacement block in full regardless of its scores. Partial and budget-limited
reports from sessions without infrastructure errors remain eligible in their
original blocks. If a replacement also encounters an infrastructure failure,
its affected comparison remains inconclusive.

Seal both sets of blind judgments before disclosing allocations. Report the
registered round and the replacement-block comparison separately.
