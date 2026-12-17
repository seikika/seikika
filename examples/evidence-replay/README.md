# Measure coverage once in Seikika's own checkout

This maintainer example exercises the [internal pilot](../../docs/design/evidence-admission.md).
It uses the debug CLI built from this revision and a clean Git checkout. The handoff files
are private to this run. Other repositories should continue using their live checks.

## Run two consumers

From the repository root on Linux, install the [self-portal tools](../../.seikika/README.md)
and PyYAML from the [pinned requirements](../reference-portal/tools/requirements.txt).
Use Bash and a private temporary directory outside the checkout.

```bash
(
  set -eu
  work=$(mktemp -d)
  mise run evidence:self "$work/inputs"
  plan="$work/inputs/plan.json"
  export SEIKIKA_INTERNAL_SELF_PLAN="$plan"
  export SEIKIKA_INTERNAL_SELF_SHA256="$(sha256sum "$plan" | cut -d' ' -f1)"
  cli=target/debug/seikika
  "$cli" report .seikika --skip runner,github-actions --baseline .seikika/results.json --ci
  "$cli" assess check .seikika --skip runner,github-actions --queue -o json > "$work/queue.json"
  printf 'Private working directory %s\n' "$work"
)
```

The publisher prints six Rust execution events. Both consumers print a `reused`
event with the same attempt and digest for each selected source. Each computes
its own scores. Plain assessment listings can skip measurements outside their rubrics.

The subshell clears the settings when it exits. Discard the temporary directory after
checking the results. It includes raw coverage paths. For an independent observation,
run the block again in a fresh directory. To use live collection, omit the publisher
and both variables.

## Rehearse a proposed contract

The [separate experiment](../../experiments/evidence-contract/README.md) can
check the five captured sources, split the Rust rows into signed packets and
verify their values and observation times. To include it, run the following inside the
subshell above after exporting the digest.

```bash
native=$(mise run evidence:pin "$work/inputs")
SEIKIKA_TRIAL_NATIVE="$native" SEIKIKA_TRIAL_EXPORT="$work/observation.json" \
SEIKIKA_TRIAL_INPUTS="$work/inputs" SEIKIKA_TRIAL_SHA256="$SEIKIKA_INTERNAL_SELF_SHA256" \
  mise run rehearse:evidence "$work/report"
```

Open `$work/report/index.html` and choose **Immutable observations**.
Operations should show **Exercised**. Without the pinned capture that check
stays open. The four [candidate readers](../../experiments/evidence-contract/alternatives/README.md)
each replay 19 inputs including the five receipts already captured here.
No coverage suite or lint job runs again for the comparison.

Under **Typed observation candidate**, each Go and Python pairing should
show twelve exchanges. The six extra records come from an independent
interpretation of the retained LCOV traces. Keep the exported file in the
private working directory. For the opt-in [CI and Pages comparison](../../experiments/evidence-contract/candidate/README.md#opt-in-on-a-pull-request)
check the separate job summary for six actual matches. Pages continues to
collect its own evidence.

Choose **Attestation** to inspect the signed incorrect claim, then **Hybrid**
to see what verification loses when the native blob expires. The two
[local sites](../../experiments/evidence-contract/sites/README.md) exercise
three synthetic values separately from the private measurements. The
report also contains 14 simulations and an independently scorable portal.
Keep all experimental packets out of product inputs.

## Check rejection without changing the checkout

```bash
cargo test --locked -p seikika-cli --test evidence
```

The tests create disposable Git repositories. They check that a missing receipt,
a changed checkout or an incorrect job identity stops evaluation, and a completed
measurement can still fail its scorecard.
