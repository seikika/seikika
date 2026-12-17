---
date: 2026-12-17
---

# Evidence contract alternatives

The four representations preserved the same expected facts in a bounded
trial. Each can carry or produce an incorrect decision. Keep the public
contract open. See the [design](../design/evidence-contract.md) and
[standards review](../../experiments/evidence-contract/alternatives/standards.md).

## Reproduction

Start with the [lab prerequisites](../../experiments/evidence-contract/README.md).
Run at the checkout root on Linux. The experiment uses installed maintainer
tools, their standard libraries and the existing draft implementations.
It introduces no third-party dependency or hosted integration. The format
review consulted public specifications. The two providers of exported data
were the already checked-in Actions and npm fixtures.

```sh
node --test experiments/evidence-contract/alternatives.test.mjs
node --test experiments/evidence-contract/sites/index.test.mjs
work=$(mktemp -d)
mise run rehearse:evidence "$work/report"
target/debug/seikika report "$work/report/portal" --fixtures
```

Separate agents wrote each encoder and reader from a shared harness brief.
A separate reviewer challenged the standards choices and another probed
the code. The drivers, parsers, expected inputs and release process are
shared. This is a functional experiment. It measures neither user preference
nor throughput. For real pilot receipts follow the [measured example](../../examples/evidence-replay/README.md)
on a clean checkout. That variant adds five inputs to every design.

## Observations and losses

On the 14 offline inputs the native stream used 8,818 bytes, normalized
5,351, attestation 11,138 and hybrid 14,433 including 3,549 detached bytes.
These counts are specific to the fixture mix and encoding. The fault probes
and correction drill are separate. The two CloudEvents streams are isolated
so a shared event identity cannot collapse distinct payloads.

- A deliberately wrong producer projection moved 76% to 100% in three
  designs. This included a valid signed claim. A faulty native parser
  produced the same change in the fourth. Each would reverse an 80% gate.
- Two representations retained the original and its synthetic private
  marker. The hybrid check detected the disagreement with the original
  present and returned unknown after the blob became unavailable.
- One execution supplied two linked interpretations. An old evaluator
  withheld the corrected interpretation and both became unavailable after
  withdrawing their parent. This is one dependency edge.
- The file spool and SQLite sites each recovered three observations after
  process kills before and after commit. Both withheld the first decision
  after revocation even when a different key signed the same body. One
  policy accepted 82% while the other rejected it.
- The generated portal reported the 24 questions individually. A Chromium
  check exercised four designs, four commitments and 14 traces at widths
  of 320, 390 and 1280 pixels.

## Counterexamples that changed the implementation

An early site accepted a mixed-source stream. The controller now checks
stream identity before spawning a reader. A reviewer demonstrated that NaN
could become a signed null, changing the meaning of an abstention. Typed
writers now reject lossy serialization. A verified hybrid blob shared the
sender's mutable buffer. The reader now copies it. A first dependency
projection relied on an unbound lockfile. The input now includes the
registry export and the lockfile. Preserve the regression tests when
trying another format.

The controlled packet pin and known answers do not prove source honesty.
No independently administered site, deployed provider, full historical
replay, transitive withdrawal or physical erasure was observed. The
[earlier rehearsal](2026-12-16-evidence-topology-and-conformance.md)
documents the separate scalar protocol and its previous scoring system.
